// Read Windows performance counters only. No process injection or device hooks.
use std::{collections::HashMap, mem::size_of, ptr::null_mut};
use windows_sys::Win32::System::Performance::*;
pub struct Gpu {
    query: isize,
    counter: isize,
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
impl Gpu {
    pub fn open() -> Option<Self> {
        let mut q = 0;
        // SAFETY: PDH owns the counter until the query is closed on this worker.
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
                return None;
            }
            let mut gpu = Self {
                query: q,
                counter: 0,
            };
            let path: Vec<_> = r"\GPU Engine(*)\Utilization Percentage"
                .encode_utf16()
                .chain([0])
                .collect();
            if PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut gpu.counter) != 0 {
                return None;
            }
            PdhCollectQueryData(q);
            Some(gpu)
        }
    }
    pub fn sample(&self) -> Option<f64> {
        // SAFETY: bound both the returned array and each UTF-16 name to the aligned allocation.
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut len, mut n) = (0, 0);
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut len,
                &mut n,
                null_mut(),
            ) != PDH_MORE_DATA
                || !(1..=4194304).contains(&len)
            {
                return None;
            }
            let mut data = vec![0u64; (len as usize).div_ceil(8)];
            let ptr = data.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut len, &mut n, ptr)
                != 0
                || n as usize > data.len() * 8 / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return None;
            }
            let mut engines = HashMap::new();
            let base = ptr as usize;
            let end = base + data.len() * 8;
            for item in std::slice::from_raw_parts(ptr, n as usize) {
                let start = item.szName as usize;
                if start < base || start >= end || start % 2 != 0 || item.FmtValue.CStatus > 1 {
                    continue;
                }
                let slice = std::slice::from_raw_parts(item.szName, ((end - start) / 2).min(1024));
                let name = String::from_utf16_lossy(&slice[..slice.iter().position(|&v| v == 0)?]);
                let value = item.FmtValue.Anonymous.doubleValue;
                if name.contains("engtype_3D") && value.is_finite() {
                    if let Some((_, key)) = name.split_once("_luid_") {
                        *engines.entry(key.to_owned()).or_insert(0.) += value;
                    }
                }
            }
            engines
                .into_values()
                .reduce(f64::max)
                .map(|v| v.clamp(0., 100.))
        }
    }
}
