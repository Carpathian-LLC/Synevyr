use super::CallAt;

#[test]
fn parse_reads_back_every_id_it_writes() {
    let at = CallAt { run: 12, position: 3, round: 0, seq: 7 };
    assert_eq!(at.id(), "r12-3-0-7");
    assert_eq!(CallAt::parse(&at.id()), Some(at));
}

#[test]
fn parse_of_an_id_no_run_call_has_is_none() {
    for id in [
        "",
        "r",
        "r1",
        "r1-0-0",
        "r1-0-0-0-0",
        "r1-0-0-x",
        "r01-0-0-0",
        "r+1-0-0-0",
        "R1-0-0-0",
        "c-0000-0-0",
        "r-1-0-0-0",
    ] {
        assert_eq!(CallAt::parse(id), None, "{id}");
    }
}
