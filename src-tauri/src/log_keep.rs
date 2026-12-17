pub(crate) const HEAD: usize = 400;
pub(crate) const IN_MEMORY: usize = 4000;
pub(crate) const DROPPED_AT_ONCE: usize = 1000;

pub(crate) fn marker(count: usize) -> String {
    format!("... {count} lines left out here: the start of this session is above, the newest lines below ...")
}

pub(crate) fn trim(log: &mut Vec<String>, head: &mut Vec<String>, omitted: &mut usize) {
    if log.len() <= IN_MEMORY {
        return;
    }
    if *omitted == 0 && head.is_empty() {
        *head = log[..HEAD.min(log.len())].to_vec();
    }
    log.drain(..DROPPED_AT_ONCE);
    *omitted += DROPPED_AT_ONCE;
}

fn kept_head(head: &[String], omitted: usize) -> &[String] {
    &head[..head.len().min(omitted)]
}

pub(crate) fn joined(head: &[String], omitted: usize, tail: &[String]) -> Vec<String> {
    let start = kept_head(head, omitted);
    let mut out = start.to_vec();
    let gap = omitted - start.len();
    if gap > 0 {
        out.push(marker(gap));
    }
    out.extend_from_slice(tail);
    out
}

pub(crate) fn for_file(
    head: &[String],
    omitted: usize,
    tail: &[String],
    max: usize,
) -> Vec<String> {
    let cap = HEAD.min(max / 2);
    let (start, gap, rest): (&[String], usize, &[String]) = if omitted == 0 {
        let h = cap.min(tail.len());
        (&tail[..h], 0, &tail[h..])
    } else {
        let start = kept_head(head, omitted);
        let start = &start[..start.len().min(cap)];
        (start, omitted - start.len(), tail)
    };
    let mut out = start.to_vec();
    if start.len() + rest.len() + usize::from(gap > 0) <= max {
        if gap > 0 {
            out.push(marker(gap));
        }
        out.extend_from_slice(rest);
        return out;
    }
    let room = max - start.len() - 1;
    let cut = rest.len() - room;
    out.push(marker(gap + cut));
    out.extend_from_slice(&rest[cut..]);
    out
}

#[derive(Debug, PartialEq)]
pub(crate) struct Page {
    pub from: usize,
    pub lines: Vec<String>,
    pub head: Vec<String>,
    pub omitted: usize,
}

pub(crate) fn page(head: &[String], omitted: usize, tail: &[String], from: usize) -> Page {
    let start = from.max(omitted);
    Page {
        from: start,
        lines: tail.iter().skip(start - omitted).cloned().collect(),
        head: if from < omitted {
            kept_head(head, omitted).to_vec()
        } else {
            Vec::new()
        },
        omitted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Log {
        lines: Vec<String>,
        head: Vec<String>,
        omitted: usize,
    }

    impl Log {
        fn push(&mut self, n: usize) {
            self.lines.push(format!("line {n}"));
            trim(&mut self.lines, &mut self.head, &mut self.omitted);
        }
    }

    struct Viewer {
        count: usize,
        start: usize,
        lines: Vec<String>,
        head: Vec<String>,
    }

    impl Viewer {
        fn poll(&mut self, log: &Log) {
            let view = page(&log.head, log.omitted, &log.lines, self.count);
            self.count = view.from + view.lines.len();
            let mut joined = if view.from == 0 {
                Vec::new()
            } else {
                std::mem::take(&mut self.lines)
            };
            joined.extend(view.lines);
            if !view.head.is_empty() {
                self.head = view.head;
            } else if self.head.is_empty() && self.start == 0 && joined.len() > IN_MEMORY {
                self.head = joined[..HEAD].to_vec();
            }
            let over = joined.len().saturating_sub(IN_MEMORY);
            self.lines = joined[over..].to_vec();
            self.start = self.count - self.lines.len();
        }
    }

    #[test]
    fn a_long_session_keeps_its_start_and_its_newest_lines_and_paging_stays_right() {
        let mut log = Log {
            lines: Vec::new(),
            head: Vec::new(),
            omitted: 0,
        };
        let mut follower = Viewer {
            count: 0,
            start: 0,
            lines: Vec::new(),
            head: Vec::new(),
        };
        let total = 12_345;
        for n in 0..total {
            log.push(n);
            if n % 37 == 0 {
                follower.poll(&log);
            }
        }
        follower.poll(&log);
        assert_eq!(log.omitted + log.lines.len(), total);
        assert!(log.lines.len() <= IN_MEMORY);
        assert_eq!(log.head.len(), HEAD);
        assert_eq!(log.head[0], "line 0");
        assert_eq!(log.head[HEAD - 1], format!("line {}", HEAD - 1));
        assert_eq!(follower.count, total);
        assert_eq!(
            follower.lines.last().unwrap(),
            &format!("line {}", total - 1)
        );
        assert_eq!(
            follower.lines[0],
            format!("line {}", follower.start),
            "the viewer's line numbers match the log's"
        );
        assert_eq!(follower.head[0], "line 0");

        let mut late = Viewer {
            count: 0,
            start: 0,
            lines: Vec::new(),
            head: Vec::new(),
        };
        late.poll(&log);
        assert_eq!(late.head.len(), HEAD);
        assert_eq!(late.start, log.omitted);
        assert_eq!(late.lines[0], format!("line {}", log.omitted));
        let again = page(&log.head, log.omitted, &log.lines, late.count);
        assert!(again.head.is_empty() && again.lines.is_empty());
        assert_eq!(again.from, total);

        let whole = joined(&log.head, log.omitted, &log.lines);
        assert_eq!(whole.len(), HEAD + 1 + log.lines.len());
        assert_eq!(whole[HEAD], marker(log.omitted - HEAD));
        assert_eq!(whole[HEAD + 1], format!("line {}", log.omitted));

        let file = for_file(&log.head, log.omitted, &log.lines, 2000);
        assert_eq!(file.len(), 2000);
        assert_eq!(file[0], "line 0");
        assert_eq!(file[HEAD - 1], format!("line {}", HEAD - 1));
        assert_eq!(file[HEAD], marker(total - HEAD - (2000 - HEAD - 1)));
        assert_eq!(file.last().unwrap(), &format!("line {}", total - 1));
    }

    #[test]
    fn short_logs_stay_whole_and_a_middle_sized_one_keeps_its_start_in_the_file() {
        let lines: Vec<String> = (0..1500).map(|n| format!("l{n}")).collect();
        assert_eq!(for_file(&[], 0, &lines, 2000), lines);
        assert_eq!(joined(&[], 0, &lines), lines);
        let lines: Vec<String> = (0..3000).map(|n| format!("l{n}")).collect();
        let file = for_file(&[], 0, &lines, 2000);
        assert_eq!(file.len(), 2000);
        assert_eq!(file[0], "l0");
        assert_eq!(file[HEAD - 1], format!("l{}", HEAD - 1));
        assert_eq!(file[HEAD], marker(1001));
        assert_eq!(file[HEAD + 1], "l1401");
        assert_eq!(file.last().unwrap(), "l2999");
        let mut log = lines.clone();
        log.extend((3000..4001).map(|n| format!("l{n}")));
        let (mut head, mut omitted) = (Vec::new(), 0);
        trim(&mut log, &mut head, &mut omitted);
        assert_eq!((head.len(), omitted, log.len()), (HEAD, 1000, 3001));
        let file = for_file(&head, omitted, &log, 2000);
        assert_eq!(file.len(), 2000);
        assert_eq!(file[HEAD], marker(4001 - 1999));
    }
}
