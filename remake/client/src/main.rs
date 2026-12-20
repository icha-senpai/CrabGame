mod assets;
mod ui;

use assets::GameAssets;
use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use ui::GameShell;

fn main() -> gpui::Result<()> {
    gpui_platform::application()
        .with_assets(GameAssets::new()?)
        .run(|cx: &mut App| {
            ui::bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1180.0), px(780.0)), cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let window = cx.open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("CrabGame — Remake preview".into()),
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
