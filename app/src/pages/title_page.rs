use iced::{
    widget::{button, pick_list, row, text, Column},
    Element,
};

use crate::types::{GameMode, Message};

pub fn view<'a>(game_mode: GameMode) -> Element<'a, Message> {
    let mut content = Column::new().spacing(10);

    // Game Mode Selection
    content = content.push(
        row![
            text("Mode:"),
            pick_list(&GameMode::ALL[..], Some(game_mode), Message::SelectMode),
        ]
        .spacing(10),
    );

    content
        .push(button("Start").on_press(Message::Start))
        .into()
}
