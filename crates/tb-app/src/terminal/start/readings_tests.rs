use super::{card_bytes, cpu_times};

/// Bugs: bytes that pass a bridge are counted again; the sent bytes are read from another column.
#[test]
fn network_bytes_are_those_of_the_cards() {
    let table = "Inter-|   Receive    |  Transmit
 face |bytes packets errs drop fifo frame compressed multicast|bytes packets
    lo: 900 9 0 0 0 0 0 0 900 9 0 0 0 0 0 0
 wlan0: 100 1 2 3 4 5 6 7 20 1 0 0 0 0 0 0
docker0: 50 1 0 0 0 0 0 0 50 1 0 0 0 0 0 0
  eth0:5 1 0 0 0 0 0 0 7 1 0 0 0 0 0 0
";
    let card = |name: &str| matches!(name, "wlan0" | "eth0");
    assert_eq!(card_bytes(table, card), Some([105, 27]));
    assert_eq!(card_bytes(table, |_| false), None);
}

/// Bugs: waiting for the disk counts as work; guest time is counted twice.
#[test]
fn processor_time_at_work_is_not_idle_or_waiting() {
    let stat = "cpu  10 20 30 400 50 6 7 8 9 9\ncpu0 1 1 1 1 1 1 1 1 1 1\n";
    assert_eq!(cpu_times(stat), Some([81, 531]));
}
