// Minimal static Slint window: no timers, no animations, no property changes.
// Idle CPU here is Slint's own event-loop/backend cost on Windows, with nothing
// in the app driving a repaint. Compare against repros/egui-idle.
slint::slint! {
    export component W inherits Window {
        width: 360px;
        height: 220px;
        title: "slint idle";
        background: #1e1e1e;
        Text {
            text: "idle";
            color: #d4d4d4;
        }
    }
}

fn main() {
    W::new().unwrap().run().unwrap();
}
