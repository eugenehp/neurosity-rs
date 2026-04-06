//! Example: subscribe to focus and calm streams for 30 seconds.
use neurosity::prelude::*;
use neurosity::stream::{SubscribeOptions, StreamKind};
use std::time::Duration;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let device_id = std::env::var("NEUROSITY_DEVICE_ID").expect("Set NEUROSITY_DEVICE_ID");
    let email     = std::env::var("NEUROSITY_EMAIL").expect("Set NEUROSITY_EMAIL");
    let password  = std::env::var("NEUROSITY_PASSWORD").expect("Set NEUROSITY_PASSWORD");
    let mut client = NeurosityClient::new(&device_id);
    client.login(&Credentials { email, password })?;
    println!("Streaming for 30 s (Ctrl-C to stop)…\n");
    let opts = SubscribeOptions {
        interval: Duration::from_millis(500),
        streams:  vec![StreamKind::Focus, StreamKind::Calm, StreamKind::Status],
    };
    let sub = client.subscribe(opts, |event| {
        match event {
            NeurosityEvent::Focus(f)  => println!("Focus:  {:.1}%", f.probability * 100.0),
            NeurosityEvent::Calm(c)   => println!("Calm:   {:.1}%", c.probability * 100.0),
            NeurosityEvent::Status(s) => println!("State:  {},  Battery: {:.0}%", s.state, s.battery),
            NeurosityEvent::Error(e)  => eprintln!("Error:  {e}"),
            _ => {}
        }
    })?;
    std::thread::sleep(Duration::from_secs(30));
    sub.stop();
    println!("Done.");
    Ok(())
}
