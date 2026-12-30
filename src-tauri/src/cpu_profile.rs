use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cpu {
    pub hybrid: bool,
    pub x3d: bool,
    pub threads: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pair {
    pub workers: u64,
    pub async_compute: bool,
}

const WIDE: Pair = Pair {
    workers: 8,
    async_compute: false,
};
const SAFE: Pair = Pair {
    workers: 5,
    async_compute: true,
};
const PORTS_OWN: Pair = Pair {
    workers: 0,
    async_compute: true,
};
const HYBRID_FROM: usize = 16;

pub(crate) fn pair(profile: &str, cpu: Cpu) -> Option<Pair> {
    let hybrid = if cpu.threads < HYBRID_FROM {
        SAFE
    } else {
        WIDE
    };
    match profile {
        "x3d" => Some(WIDE),
        "hybrid" => Some(hybrid),
        "safe" => Some(SAFE),
        "auto" if cpu.x3d => Some(WIDE),
        "auto" if cpu.hybrid => Some(hybrid),
        "auto" => Some(PORTS_OWN),
        _ => None,
    }
}

pub(crate) fn two_kinds_of_cores(raw: &[u8]) -> bool {
    let dword = |at: usize| {
        raw.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (mut classes, mut at) = (std::collections::BTreeSet::new(), 0usize);
    while let (Some(kind), Some(size)) = (dword(at), dword(at + 4)) {
        let size = size as usize;
        if size < 8 || at + size > raw.len() {
            break;
        }
        if kind == 0 {
            classes.extend(raw.get(at + 9).copied());
        }
        at += size;
    }
    classes.len() > 1
}

pub(crate) fn here() -> Cpu {
    static HERE: OnceLock<Cpu> = OnceLock::new();
    *HERE.get_or_init(|| Cpu {
        hybrid: two_kinds_of_cores(&crate::platform::processor_records()),
        x3d: crate::platform::registry_string(
            true,
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            Some("ProcessorNameString"),
        )
        .is_some_and(|name| name.to_ascii_uppercase().contains("X3D")),
        threads: std::thread::available_parallelism().map_or(0, usize::from),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_processor_gets_the_pair_tequila_measured_for_it() {
        let cpu = |hybrid, x3d, threads| Cpu {
            hybrid,
            x3d,
            threads,
        };
        assert_eq!(pair("auto", cpu(true, false, 20)), Some(WIDE));
        assert_eq!(pair("auto", cpu(true, false, 12)), Some(SAFE));
        assert_eq!(pair("auto", cpu(false, true, 16)), Some(WIDE));
        assert_eq!(pair("auto", cpu(false, false, 12)), Some(PORTS_OWN));
        assert_eq!(pair("safe", cpu(true, false, 20)), Some(SAFE));
        assert_eq!(pair("custom", cpu(true, false, 20)), None);
        assert_eq!(pair("new-word", cpu(true, false, 20)), None);
    }

    #[test]
    fn two_kinds_of_cores_are_told_from_the_records_windows_gives() {
        let core = |class: u8| {
            let mut record = vec![0u8; 48];
            record[4] = 48;
            record[9] = class;
            record
        };
        assert!(two_kinds_of_cores(&[core(1), core(1), core(0)].concat()));
        assert!(!two_kinds_of_cores(&[core(0), core(0)].concat()));
        assert!(!two_kinds_of_cores(&core(1)[..20]));
        assert!(!two_kinds_of_cores(&[]));
    }

    #[test]
    fn this_pc_is_read() {
        let cpu = here();
        println!("{cpu:?} auto {:?}", pair("auto", cpu));
        assert!(cpu.threads > 0);
    }
}
