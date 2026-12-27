//! Win+R: one line to run, in Smooth's glass.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;

pub fn size(_st: &State, ctx: Ctx) -> (f32, f32) {
    (560.0f32.min(ctx.w - 24.0), 152.0)
}

pub fn draw(ui: &mut Ui) {
    let (c, mut a) = (ui.c, ui.p.area().inset(18.0, 16.0));
    let mut head = a.cut_top(24.0);
    ui.text(tr("Run"), head.cut_left(120.0), 15.0, 600, c.text);
    ui.right("Win + R", head, 12.5, 400, c.dim);
    a.cut_top(10.0);
    ui.field(a.cut_top(46.0), Field::Run, tr("Type a program, folder, document or address"), Some(g::RIGHT), 15.0);
    a.cut_top(12.0);
    ui.text(tr("Enter runs it. Esc closes."), a.cut_top(18.0), 12.0, 400, c.dim);
}
