//! The window with the sound effects that Voicemeeter Potato has for one strip or bus.

use crate::mixer::Line;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Pixels, Role, Window, div, px};

/// An effect, and what it does in plain words.
type Effect = (&'static str, &'static str);

const EQUALIZER: Effect = ("Equalizer: 6 bands", "Makes chosen low, middle or high sounds louder or quieter.");
const TONE: Effect = ("Equalizer: Bass, middle, treble", "A simple equalizer with three sliders.");
const LIMITER: Effect = ("Limiter", "Stops sound from going above a chosen level.");
const VOCAL_REMOVER: Effect = ("Vocal Remover", "Takes the singing out of music.");

/// From the table "Proposed Kinds" in spec 003. Voicemeeter itself accepts more, without any effect.
fn available(line: Line) -> Vec<Effect> {
    match line {
        Line::Strip(0..=4) => vec![
            ("Reverb", "Adds the echo of a room."),
            ("Delay", "Adds repeating echoes."),
            ("Modulation", "Makes the sound swirl or thicken."),
            ("Colour", "Makes a voice warmer, brighter or thinner."),
            EQUALIZER,
            ("Noise Gate", "Silences the input while nobody is speaking."),
            ("Noise Remover", "Reduces steady noise such as fans, also while speaking."),
            ("Compressor", "Makes quiet and loud speech closer in volume."),
            LIMITER,
            ("Voice Changer", "Makes a voice higher, lower or different in character."),
        ],
        Line::Strip(6) => vec![VOCAL_REMOVER, TONE, LIMITER],
        Line::Strip(_) => vec![TONE, LIMITER],
        Line::Bus(_) => vec![EQUALIZER, LIMITER],
    }
}

/// Enough for the whole list; on a small screen it scrolls.
pub fn window_height(line: Line) -> Pixels {
    px(190. + 53. * available(line).len() as f32)
}

pub struct Effects {
    pub line: Line,
    pub title: String,
}

impl Render for Effects {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grey = cx.theme().muted_foreground;
        let kind = if matches!(self.line, Line::Strip(_)) { "strip" } else { "bus" };
        let effects = available(self.line).into_iter().enumerate().map(|(i, (name, explanation))| {
            div()
                .id(("effect", i))
                .role(Role::ListItem)
                .aria_label(format!("{name}. {explanation}"))
                .test_support()
                .child(name)
                .child(div().text_xs().text_color(grey).child(explanation))
        });
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(self.title.clone()))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .gap_3()
                    .child(div().font_semibold().child(format!("Effects this {kind} can have")))
                    .child(
                        div()
                            .id("effects")
                            .role(Role::List)
                            .v_flex()
                            .flex_1()
                            .min_h_0()
                            .gap_2()
                            .overflow_y_scroll()
                            .children(effects),
                    )
                    // TODO(SOUND_FX_PAGE): enable it and open the Sound Fx page, see FR-018 of spec 003.
                    .child(Button::new("add-effects").primary().label("Add effects").disabled(true))
                    .child(div().text_xs().text_color(grey).child("The Sound Fx page is not ready yet.")),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{advance, open};
    use crate::remote::fake::Fake;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt as _;
    use std::sync::Arc;

    #[gpui_kit::test]
    fn the_button_opens_one_window_with_what_fits(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let main = open(cx, fake.clone(), 1900., 1000.);
        for line in Line::all() {
            let before = cx.windows();
            for _ in 0..2 {
                cx.update_window(main, |_, window, cx| {
                    window.render_frame(cx);
                    window.click(("effects", line.index()), cx);
                })
                .unwrap();
                advance(cx, 100);
            }
            let new: Vec<_> = cx.windows().into_iter().filter(|window| !before.contains(window)).collect();
            assert_eq!(new.len(), 1, "{line:?}");
            let shown = cx
                .update_window(new[0], |_, window, cx| {
                    window.render_frame(cx);
                    (0..20usize).map_while(|i| window.try_find(("effect", i))).count()
                })
                .unwrap();
            let expected = match line {
                Line::Strip(0..=4) => 10,
                Line::Strip(6) => 3,
                _ => 2,
            };
            assert_eq!(shown, expected, "{line:?}");
        }
        assert_eq!(fake.take_writes(), [""; 0]);
    }
}
