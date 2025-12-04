//! wgpu-3dwalker - 3D Walker Game with wgpu
//!
//! GPU統一アーキテクチャによる3Dゲーム

use winit::{
    event::{Event, WindowEvent},
    event_loop::EventLoop,
    window::WindowBuilder,
};

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().unwrap();
    let window = WindowBuilder::new()
        .with_title("wgpu 3D Walker")
        .with_inner_size(winit::dpi::LogicalSize::new(1280, 720))
        .build(&event_loop)
        .unwrap();

    // TODO: wgpu初期化
    // TODO: レンダラー作成
    // TODO: ゲームループ

    event_loop.run(move |event, elwt| {
        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    elwt.exit();
                }
                WindowEvent::RedrawRequested => {
                    // TODO: 描画処理
                }
                _ => {}
            },
            _ => {}
        }
    }).unwrap();
}
