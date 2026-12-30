use super::*;
pub(super) fn field<'a>(label: &str, value: &str) -> w::TextInput<'a, Msg> {
    w::text_input(label, value).style(|theme, state| {
        use w::text_input::Status::*;
        let edge = match state {
            Focused => CYAN,
            Hovered => cyan_tint(0.60),
            _ => color!(0x48484e),
        };
        w::text_input::Style {
            background: BG.into(),
            border: iced::border::rounded(5).width(1.).color(edge),
            placeholder: DIM,
            selection: cyan_tint(0.30),
            ..w::text_input::default(theme, state)
        }
    })
}
pub(super) fn scroll(theme: &Theme, state: w::scrollable::Status) -> w::scrollable::Style {
    use w::scrollable::Status::*;
    let mut style = w::scrollable::default(theme, state);
    let hot = matches!(
        state,
        Dragged { .. }
            | Hovered {
                is_vertical_scrollbar_hovered: true,
                ..
            }
    );
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = Default::default();
        rail.scroller.color = if hot { CYAN } else { color!(0x56565d) };
        rail.scroller.border = iced::border::rounded(3);
    }
    style
}
