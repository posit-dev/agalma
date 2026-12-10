//! The `table` section: title slots, the heading / body / column /
//! stub cell cascades, region rules, and the padding / alignment
//! fields.

use super::element::{emit_line_element, emit_rect_element, emit_slot, emit_text_element};
use super::scalar::fmt_length;
use super::{Emitter, Empty};
use crate::theme::table::{RegionRules, TableCellTheme, TableHeading, TableRules, TableTheme};
use crate::theme::Alternating;
use crate::yaml::words;

/// A `TableCellTheme`'s entries: text / background slots and the
/// sparse padding.
fn emit_cell_theme(w: &mut Emitter, cell: &TableCellTheme, base: &TableCellTheme) {
    emit_slot(w, "text", &cell.text, &base.text, emit_text_element);
    emit_slot(
        w,
        "background",
        &cell.background,
        &base.background,
        emit_rect_element,
    );
    w.opt_margin_field("padding", &cell.padding, &base.padding);
}

/// A cell layer that emits even when empty (`heading.stub_head` and
/// friends load as the empty map).
fn emit_cell_layer(w: &mut Emitter, key: &str, cell: &TableCellTheme, base: &TableCellTheme) {
    if !w.full() && cell == base {
        return;
    }
    let opened = w.open_map(key);
    emit_cell_theme(w, cell, base);
    w.close_map(key, opened, Empty::Emit);
}

/// The `table.rules` map, one `RegionRules` per region.
fn emit_rules(w: &mut Emitter, rules: &TableRules, base: &TableRules) {
    let regions: [(&str, &RegionRules, &RegionRules); 9] = [
        ("all", &rules.all, &base.all),
        ("header", &rules.header, &base.header),
        ("labels", &rules.labels, &base.labels),
        ("stub", &rules.stub, &base.stub),
        ("body", &rules.body, &base.body),
        ("summary", &rules.summary, &base.summary),
        ("grand_summary", &rules.grand_summary, &base.grand_summary),
        ("footer", &rules.footer, &base.footer),
        ("row_group", &rules.row_group, &base.row_group),
    ];
    for (key, region, b) in regions {
        if !w.full() && region == b {
            continue;
        }
        let opened = w.open_map(key);
        emit_slot(
            w,
            "horizontal",
            &region.horizontal,
            &b.horizontal,
            emit_line_element,
        );
        emit_slot(
            w,
            "vertical",
            &region.vertical,
            &b.vertical,
            emit_line_element,
        );
        emit_slot(w, "frame", &region.frame, &b.frame, emit_rect_element);
        w.close_map(key, opened, Empty::Emit);
    }
}

/// The `table` section.
pub(super) fn emit_table(w: &mut Emitter, table: &TableTheme, base: &TableTheme) {
    let opened = w.open_map("table");
    for (key, slot, b) in [
        ("title", &table.title, &base.title),
        ("subtitle", &table.subtitle, &base.subtitle),
        ("caption", &table.caption, &base.caption),
        ("footnote", &table.footnote, &base.footnote),
    ] {
        emit_slot(w, key, slot, b, emit_text_element);
    }
    if w.differs(&table.heading, &base.heading) {
        let opened = w.open_map("heading");
        let h: &TableHeading = &table.heading;
        emit_cell_layer(w, "all", &h.all, &base.heading.all);
        emit_cell_layer(w, "spanner", &h.spanner, &base.heading.spanner);
        emit_cell_layer(
            w,
            "column_label",
            &h.column_label,
            &base.heading.column_label,
        );
        emit_cell_layer(w, "stub_head", &h.stub_head, &base.heading.stub_head);
        w.close_map("heading", opened, Empty::Emit);
    }
    for (key, a, b) in [
        ("body", &table.body, &base.body),
        ("columns", &table.columns, &base.columns),
    ] {
        if !w.full() && a == b {
            continue;
        }
        let opened = w.open_map(key);
        let a: &Alternating<TableCellTheme> = a;
        emit_cell_layer(w, "all", &a.all, &b.all);
        emit_cell_layer(w, "odd", &a.odd, &b.odd);
        emit_cell_layer(w, "even", &a.even, &b.even);
        w.close_map(key, opened, Empty::Emit);
    }
    emit_cell_layer(w, "stub", &table.stub, &base.stub);
    emit_cell_layer(w, "row_group", &table.row_group, &base.row_group);
    emit_cell_layer(w, "summary", &table.summary, &base.summary);
    emit_cell_layer(
        w,
        "grand_summary",
        &table.grand_summary,
        &base.grand_summary,
    );
    if w.differs(&table.rules, &base.rules) {
        let opened = w.open_map("rules");
        emit_rules(w, &table.rules, &base.rules);
        w.close_map("rules", opened, Empty::Emit);
    }
    for (key, curr, b) in [
        ("cell_padding", &table.cell_padding, &base.cell_padding),
        ("title_padding", &table.title_padding, &base.title_padding),
        (
            "subtitle_padding",
            &table.subtitle_padding,
            &base.subtitle_padding,
        ),
        (
            "caption_padding",
            &table.caption_padding,
            &base.caption_padding,
        ),
        (
            "footnote_padding",
            &table.footnote_padding,
            &base.footnote_padding,
        ),
    ] {
        w.margin(key, *curr, *b);
    }
    if w.differs(&table.halign, &base.halign) {
        w.scalar("halign", words::word(words::HALIGN_WORDS, &table.halign));
    }
    if w.differs(&table.valign, &base.valign) {
        w.scalar("valign", words::word(words::VALIGN_WORDS, &table.valign));
    }
    if w.differs(&table.spanner_gap, &base.spanner_gap) {
        w.scalar("spanner_gap", &fmt_length(table.spanner_gap));
    }
    w.close_map("table", opened, Empty::Omit);
}
