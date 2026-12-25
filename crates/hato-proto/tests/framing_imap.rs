#![forbid(unsafe_code)]

use hato_proto::{
    ImapResponse, ImapStatus, QResyncParams, SyncCursor, format_uid_set, imap_done, imap_idle,
    imap_login, imap_logout, imap_quote, imap_select, imap_select_qresync, imap_tag,
    imap_uid_fetch, imap_uid_fetch_changed_since, parse_fetch_line, parse_imap_response_line,
    parse_select_response, parse_uid_set, parse_vanished_line,
};

fn lines(raw: &[&str]) -> Vec<String> {
    raw.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn imap_login_select_and_quoting() {
    let tag = imap_tag(7);
    assert_eq!(tag, "A0007");
    assert_eq!(
        imap_login(&tag, "aoi@example.org", "pa\"ss\\word"),
        "A0007 LOGIN \"aoi@example.org\" \"pa\\\"ss\\\\word\"\r\n"
    );
    let injected = imap_login("A1\r\nLOGOUT", "u\r\nser", "p");
    assert_eq!(injected.matches("\r\n").count(), 1);
    assert_eq!(injected, "A1LOGOUT LOGIN \"u  ser\" \"p\"\r\n");
    assert_eq!(
        imap_select("A2", "Archive \\ \"2026\""),
        "A2 SELECT \"Archive \\\\ \\\"2026\\\"\"\r\n"
    );
    assert_eq!(imap_quote("line\nbreak"), "\"line break\"");
}

#[test]
fn imap_uid_fetch_idle_and_qresync_commands() {
    assert_eq!(
        imap_uid_fetch("A3", "1:5,7", &["UID", "FLAGS", "RFC822.SIZE"]),
        "A3 UID FETCH 1:5,7 (UID FLAGS RFC822.SIZE)\r\n"
    );
    assert_eq!(imap_uid_fetch("A3", "", &[]), "A3 UID FETCH 1:* (UID)\r\n");
    assert_eq!(
        imap_uid_fetch_changed_since("A4", "1:*", &["UID", "MODSEQ"], 9001),
        "A4 UID FETCH 1:* (UID MODSEQ) (CHANGEDSINCE 9001 VANISHED)\r\n"
    );
    assert_eq!(imap_idle("A5"), "A5 IDLE\r\n");
    assert_eq!(imap_done(), "DONE\r\n");
    assert_eq!(imap_logout("A6"), "A6 LOGOUT\r\n");

    let cursor = SyncCursor::new(42, 10, 99);
    let params = QResyncParams::from_cursor(&cursor);
    assert_eq!(params.format(), "(42 99)");
    assert_eq!(
        imap_select_qresync("A7", "INBOX", &params),
        "A7 SELECT \"INBOX\" (QRESYNC (42 99))\r\n"
    );
    let params = params.with_known_uids(&[9, 1, 2, 3, 5]);
    assert_eq!(params.format(), "(42 99 1:3,5,9)");
    assert_eq!(
        imap_select_qresync("A8", "INBOX", &params),
        "A8 SELECT \"INBOX\" (QRESYNC (42 99 1:3,5,9))\r\n"
    );
}

#[test]
fn uid_set_round_trip_and_rejects_bad_sets() {
    assert_eq!(format_uid_set(&[]), "");
    assert_eq!(format_uid_set(&[3, 1, 2, 7, 5, 2]), "1:3,5,7");
    assert_eq!(format_uid_set(&[9]), "9");
    assert_eq!(parse_uid_set("1:3,7,9:9").unwrap(), vec![1, 2, 3, 7, 9]);
    for raw in ["", "1:", "3:1", "a", "1,,2", "1:*", "1:2000000"] {
        assert!(parse_uid_set(raw).is_err(), "{raw}");
    }
}

#[test]
fn parses_tagged_untagged_and_continuation_lines() {
    let tagged = parse_imap_response_line("A1 OK [READ-WRITE] SELECT done\r\n").unwrap();
    assert!(tagged.is_ok());
    assert_eq!(tagged.status(), Some(ImapStatus::Ok));
    assert_eq!(
        tagged,
        ImapResponse::Tagged {
            tag: "A1".to_owned(),
            status: ImapStatus::Ok,
            text: "[READ-WRITE] SELECT done".to_owned(),
        }
    );
    let error = parse_imap_response_line("A2 NO mailbox missing").unwrap();
    assert!(error.is_error());
    assert_eq!(
        parse_imap_response_line("A3 BAD syntax").unwrap().status(),
        Some(ImapStatus::Bad)
    );
    assert_eq!(
        parse_imap_response_line("* 12 EXISTS").unwrap(),
        ImapResponse::Untagged("12 EXISTS".to_owned())
    );
    assert_eq!(
        parse_imap_response_line("+ idling").unwrap(),
        ImapResponse::Continuation("idling".to_owned())
    );
    assert_eq!(
        parse_imap_response_line("A4 BYE going away").unwrap().status(),
        Some(ImapStatus::Bye)
    );
    assert_eq!(
        parse_imap_response_line("A5 PREAUTH hi").unwrap().status(),
        Some(ImapStatus::PreAuth)
    );
    for raw in ["", "   ", "garbage", "A1 WHAT hmm"] {
        assert!(parse_imap_response_line(raw).is_err(), "{raw}");
    }
}

#[test]
fn parses_select_mailbox_status() {
    let raw = lines(&[
        "* 23 EXISTS",
        "* 3 RECENT",
        "* FLAGS (\\Answered \\Flagged \\Deleted \\Seen \\Draft)",
        "* OK [UNSEEN 12] First unseen",
        "* OK [UIDVALIDITY 3857529045] UIDs valid",
        "* OK [UIDNEXT 4392] Predicted next UID",
        "* OK [HIGHESTMODSEQ 715194045007] Highest",
        "* OK [PERMANENTFLAGS (\\Seen \\*)] Limited",
        "A1 OK [READ-ONLY] SELECT completed",
    ]);
    let status = parse_select_response(&raw).unwrap();
    assert_eq!(status.exists, Some(23));
    assert_eq!(status.recent, Some(3));
    assert_eq!(status.unseen, Some(12));
    assert_eq!(status.uid_validity, Some(3_857_529_045));
    assert_eq!(status.uid_next, Some(4392));
    assert_eq!(status.highest_modseq, Some(715_194_045_007));
    assert_eq!(
        status.flags,
        vec!["\\Answered", "\\Flagged", "\\Deleted", "\\Seen", "\\Draft"]
    );
    assert_eq!(status.permanent_flags, vec!["\\Seen", "\\*"]);
    assert!(status.read_only);
    let failed = lines(&["A1 NO SELECT failed"]);
    assert!(parse_select_response(&failed).is_err());
}

#[test]
fn parses_fetch_metadata_and_skips_other_lines() {
    let line = "* 4 FETCH (UID 4827313 FLAGS (\\Seen \\Flagged) RFC822.SIZE 44827 MODSEQ (992 12345) INTERNALDATE \"25-Dec-2026 10:24:00 +0000\")";
    let item = parse_fetch_line(line).unwrap().unwrap();
    assert_eq!(item.seq, 4);
    assert_eq!(item.uid, Some(4_827_313));
    assert_eq!(item.flags, vec!["\\Seen", "\\Flagged"]);
    assert_eq!(item.size, Some(44_827));
    assert_eq!(item.modseq, Some(992));
    assert!(parse_fetch_line("* 4 EXPUNGE").unwrap().is_none());
    assert!(parse_fetch_line("A1 OK fetch done").unwrap().is_none());
    assert!(parse_fetch_line("* 4 FETCH (UID 1 BODY[] {10}\r\n)").is_err());
    assert!(parse_fetch_line("* 4 FETCH UID 1").is_err());
    assert!(parse_fetch_line("* bad FETCH (UID 1)").is_err());
}

#[test]
fn parses_vanished_responses() {
    let vanished = parse_vanished_line("* VANISHED (EARLIER) 1:3,7")
        .unwrap()
        .unwrap();
    assert!(vanished.earlier);
    assert_eq!(vanished.uids, vec![1, 2, 3, 7]);
    let fresh = parse_vanished_line("* VANISHED 41").unwrap().unwrap();
    assert!(!fresh.earlier);
    assert_eq!(fresh.uids, vec![41]);
    assert!(parse_vanished_line("* 2 EXISTS").unwrap().is_none());
    assert!(parse_vanished_line("* VANISHED (EARLIER 1:2").is_err());
}
