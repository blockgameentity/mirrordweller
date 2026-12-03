//! Tests for the word-level bio diff.

use super::*;

const ADD: &str = "<ins>{{text}}</ins>";
const DEL: &str = "<del>{{text}}</del>";

#[test]
fn escaping_covers_the_five_characters_and_newlines() {
    assert_eq!(
        escape_html("<img src=\"x\" onerror='alert(&)'>\nnext"),
        "&lt;img src=&quot;x&quot; onerror=&#039;alert(&amp;)&#039;&gt;<br>next"
    );
    assert_eq!(escape_html(""), "");
}

#[test]
fn the_diff_marks_the_changed_words_only() {
    assert_eq!(
        format_difference_marked("hello old world", "hello new world", ADD, DEL),
        "hello <del>old</del> <ins>new</ins> world"
    );
    // An unchanged text has no marks at all.
    assert_eq!(format_difference_marked("same", "same", ADD, DEL), "same");
    // A pure addition, and a pure removal.
    assert_eq!(format_difference_marked("", "new", ADD, DEL), "<ins>new</ins>");
    assert_eq!(format_difference_marked("old", "", ADD, DEL), "<del>old</del>");
    assert_eq!(format_difference_marked("", "", ADD, DEL), "");
}

#[test]
fn the_changed_text_is_escaped_before_it_is_marked() {
    assert_eq!(
        format_difference_marked(
            "safe <script>alert(1)</script>",
            "safe <img src=x onerror=alert(1)>",
            ADD,
            DEL
        ),
        "safe <del>&lt;script&gt;alert(1)&lt;/script&gt;</del> \
<ins>&lt;img src=x onerror=alert(1)&gt;</ins>"
    );
}

#[test]
fn replacement_patterns_stay_literal() {
    assert_eq!(
        format_difference_marked("price", "cost $` and $& now", ADD, DEL),
        "<del>price</del> <ins>cost $` and $&amp; now</ins>"
    );
}

#[test]
fn line_breaks_stay_outside_the_marked_chunks() {
    assert_eq!(
        format_difference_marked("first\nold", "first\nnew", ADD, DEL),
        "first <br><del>old</del> <ins>new</ins>"
    );
    // Two breaks in a row keep no space between them, as the two trailing
    // `replace` calls in the original squeeze it out.
    assert_eq!(
        format_difference_marked("a\n\nb", "a\n\nb", ADD, DEL),
        "a <br><br>b"
    );
}

#[test]
fn the_default_markers_are_the_component_spans() {
    let html = format_difference_html("old bio", "new bio");
    // The shared word stays plain, so only the changed ones are wrapped.
    assert_eq!(
        html,
        "<span class=\"rounded bg-destructive/10 px-0.5 text-destructive line-through\">old</span> <span class=\"rounded bg-primary/10 px-0.5 text-primary\">new</span> bio"
    );
}
