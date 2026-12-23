use super::*;
use crate::features::feed::kind::Kind;

const LIMITS: Limits = Limits { max_rows: 500, persistence_disabled: false };

fn row(id: i64, at: &str) -> Row {
    Row {
        kind: Some(Kind::Gps),
        created_at: at.into(),
        row_id: Some(id),
        source_rank: Some(1),
        user_id: "usr_a".into(),
        ..Row::default()
    }
}

fn page(rows: Vec<Row>, max_sequence: i64) -> Page {
    let cursor = last_cursor(&rows);
    Page { has_more: cursor.is_some(), cursor, rows, max_sequence }
}

fn ready(rows: Vec<Row>, replay: &[(i64, Delta)]) -> Stream {
    let mut stream = Stream::default();
    stream.restart(Query::default());
    stream.land(page(rows, 5), LIMITS, replay);
    stream
}

fn added(at: &str) -> Delta {
    Delta::Add(Box::new(Row { row_id: None, source_rank: None, ..row(0, at) }))
}

#[test]
fn live_entries_newer_than_the_query_are_put_on_top_once() {
    let replay = [(4, added("old")), (6, added("new"))];
    let mut stream = ready(vec![row(1, "a")], &replay);
    let order: Vec<&str> = stream.rows.iter().map(|row| row.created_at.as_str()).collect();
    assert_eq!(order, ["new", "a"]);
    stream.apply(6, &added("again"), LIMITS);
    assert_eq!(stream.rows.len(), 2);
}

#[test]
fn entries_arriving_while_scrolled_away_are_counted() {
    let mut stream = ready(vec![row(1, "a")], &[]);
    stream.at_top = false;
    stream.apply(6, &added("b"), LIMITS);
    stream.apply(7, &added("b"), LIMITS);
    assert_eq!(stream.new_count, 1);
}

#[test]
fn a_correction_renames_the_world_of_the_row_it_names() {
    let mut stream = ready(vec![row(1, "a")], &[]);
    let id = stream.rows[0].correction_id();
    stream.correct(&id, "", "The Great Pug");
    assert_eq!(stream.rows[0].world_name, "The Great Pug");
}

#[test]
fn older_pages_append_without_repeats_and_end_when_short() {
    let mut stream = ready(vec![row(3, "c")], &[]);
    assert!(stream.wants_older(LIMITS).is_some());
    stream.append(vec![row(3, "c"), row(2, "b")], LIMITS);
    assert_eq!(stream.rows.len(), 2);
    assert!(stream.wants_older(LIMITS).is_none());
}
