use crate::{Icon, IconName, Sizable, Size};
use gpui::{
    Animation, AnimationExt as _, App, Easing, Hsla, IntoElement, ParentElement, RenderOnce,
    Styled as _, TimedTransformation, Transformation, Window, div, percentage,
    prelude::FluentBuilder as _,
};
use std::time::Duration;

const PERIOD: Duration = Duration::from_millis(800);

/// A cycling loading spinner.
#[derive(IntoElement)]
pub struct Spinner {
    size: Size,
    icon: Icon,
    animation: Option<Animation>,
    max_fps: Option<f32>,
    color: Option<Hsla>,
}

impl Spinner {
    /// Create a new loading spinner.
    pub fn new() -> Self {
        Self {
            size: Size::Medium,
            animation: None,
            max_fps: None,
            icon: Icon::new(IconName::Loader),
            color: None,
        }
    }

    /// Set specified icon for the spinner.
    ///
    /// Default is [`IconName::Loader`].
    ///
    /// Please ensure the icon used is suitable for a loading spinner.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = icon.into();
        self
    }

    /// Set the icon color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Set the rotation animation, including the cycle duration, easing and
    /// repetition. By default a full turn repeats every 800 milliseconds.
    /// The platform's reduced-motion setting still applies.
    pub fn animation(mut self, animation: Animation) -> Self {
        self.animation = Some(animation);
        self
    }

    /// Limit the frame rate of this spinner. The built-in rotation advances
    /// on the existing scene without requesting view renders. The limit also
    /// applies to a custom [`Self::animation`], replacing its frame rate cap.
    pub fn with_max_fps(mut self, max_fps: f32) -> Self {
        self.max_fps = Some(max_fps);
        self
    }

    /// Change only the easing of the current animation. Custom easing runs
    /// on each animation step instead of using the built-in scene rotation.
    pub fn ease(mut self, easing: impl Fn(f32) -> f32 + 'static) -> Self {
        let animation = self
            .animation
            .take()
            .unwrap_or_else(|| Animation::new(PERIOD).repeat());
        self.animation(animation.with_easing(easing))
    }
}

impl Sizable for Spinner {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl RenderOnce for Spinner {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let icon = self
            .icon
            .with_size(self.size)
            .when_some(self.color, |this, color| this.text_color(color));
        match self.animation {
            None => {
                let mut turn = TimedTransformation::rotation(PERIOD, Transformation::default())
                    .with_easing(Easing::EaseInOut);
                if let Some(limit) = self.max_fps {
                    turn = turn.with_max_fps(limit);
                }
                div().child(icon.timed_transform(turn))
            }
            Some(mut animation) => {
                if let Some(limit) = self.max_fps {
                    animation = animation.with_max_fps(limit);
                }
                div().child(icon.with_animation("circle", animation, |this, delta| {
                    // Easing may overshoot the fraction of a turn accepted by percentage.
                    this.transform(Transformation::rotate(percentage(delta.clamp(0., 1.))))
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Render, TestAppContext, px, size};

    struct SpinnerHost;

    impl Render for SpinnerHost {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            Spinner::new()
        }
    }

    #[gpui::test]
    fn built_in_rotation_does_not_request_layout_frames(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};
        struct Host(Rc<Cell<usize>>);
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                self.0.set(self.0.get() + 1);
                div()
                    .child(Spinner::new())
                    .child(Spinner::new().with_max_fps(20.))
            }
        }
        let renders = Rc::new(Cell::new(0));
        cx.update(|cx| cx.set_reduce_motion(false));
        let window = cx.open_window(size(px(100.), px(100.)), |_, _| Host(renders.clone()));
        cx.run_until_parked();
        let before = renders.get();
        assert!(before > 0);
        for _ in 0..4 {
            cx.background_executor
                .advance_clock(Duration::from_millis(250));
            assert_eq!(
                window
                    .update(cx, |_, w, cx| w.simulate_next_frame(cx))
                    .unwrap(),
                0
            );
            cx.run_until_parked();
        }
        assert_eq!(renders.get(), before);
    }

    #[gpui::test]
    fn reduced_motion_spinner_is_static_and_requests_no_frame(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = cx.open_window(size(px(100.), px(100.)), |_, _| SpinnerHost);
        cx.run_until_parked();

        assert_eq!(
            window
                .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                .unwrap(),
            0
        );
    }

    #[gpui::test]
    fn custom_rotation_uses_the_supplied_duration_and_easing(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};
        struct Timed(Rc<Cell<f32>>);
        impl Render for Timed {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                let progress = self.0.clone();
                Spinner::new()
                    .animation(Animation::new(Duration::from_secs(2)).repeat())
                    .ease(move |t| {
                        progress.set(t);
                        t
                    })
            }
        }
        let progress = Rc::new(Cell::new(-1.));
        cx.update(|cx| cx.set_reduce_motion(false));
        let window = cx.open_window(size(px(100.), px(100.)), |_, _| Timed(progress.clone()));
        cx.run_until_parked();
        assert!(progress.get().abs() < 0.01);
        cx.background_executor
            .advance_clock(Duration::from_millis(500));
        let frames = window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap();
        assert!(frames > 0);
        cx.run_until_parked();
        assert!((progress.get() - 0.25).abs() < 0.01, "{}", progress.get());
    }

    /// A back easing leaves `0..=1` near its end. A rotation is periodic, but
    /// `percentage` only accepts a fraction of one turn, so an overshooting
    /// easing must stay inside that range instead of tripping its assertion.
    #[gpui::test]
    fn an_overshooting_easing_stays_within_one_turn(cx: &mut TestAppContext) {
        use gpui::Context;

        fn ease_out_back(t: f32) -> f32 {
            const C1: f32 = 1.70158;
            const C3: f32 = C1 + 1.;
            1. + C3 * (t - 1.).powi(3) + C1 * (t - 1.).powi(2)
        }

        struct OvershootHost;

        impl Render for OvershootHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                Spinner::new().ease(ease_out_back)
            }
        }

        let (_, cx) = cx.add_window_view(|_, _| OvershootHost);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        // Halfway through the 0.8 s cycle the back curve is past 1.
        cx.executor().advance_clock(Duration::from_millis(400));
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }
}
