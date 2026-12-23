mod assets;
mod connection;
mod module_bindings;
mod ui;

use assets::{GameAssets, UI_FONTS};
use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use ui::GameShell;

fn main() -> gpui::Result<()> {
    gpui_platform::application()
        .with_assets(GameAssets::new()?)
        .run(|cx: &mut App| {
            if let Err(err) = cx.text_system().add_fonts(
                UI_FONTS
                    .iter()
                    .map(|bytes| std::borrow::Cow::Borrowed(*bytes))
                    .collect(),
            ) {
                eprintln!("Could not register the bundled Aetheria fonts: {err:#}");
            }
            ui::bind_keys(cx);
            ui::load_display_preferences(cx);
            let bounds = Bounds::centered(None, size(px(1600.0), px(900.0)), cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let window = cx.open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("Aetheria".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(780.0), px(560.0))),
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| GameShell::new(window, cx)),
            );
            cx.spawn(async move |cx| match window.await {
                Ok(_) => cx.update(|cx| cx.activate(true)),
                Err(error) => {
                    eprintln!("Could not open the CrabGame window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
    Ok(())
}
