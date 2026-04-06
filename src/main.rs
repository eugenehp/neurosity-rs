//! CLI: connect to the Neurosity device and print live metrics.

use neurosity::prelude::*;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let device_id = std::env::var("NEUROSITY_DEVICE_ID").expect("Set NEUROSITY_DEVICE_ID");
    let email = std::env::var("NEUROSITY_EMAIL").expect("Set NEUROSITY_EMAIL");
    let password = std::env::var("NEUROSITY_PASSWORD").expect("Set NEUROSITY_PASSWORD");
    println!("Neurosity — Rust CLI\n");
    let mut client = NeurosityClient::new(&device_id);
    client.login(&Credentials { email, password })?;
    let info = client.get_info()?;
    println!("Device: {} ({})", info.device_nickname, info.model_name);
    println!("Channels: {}, Rate: {} Hz", info.channels, info.sampling_rate);
    let status = client.get_status()?;
    println!("State: {}, Battery: {:.0}%", status.state, status.battery);
    let focus = client.focus()?;
    println!("Focus: {:.1}%", focus.probability * 100.0);
    let calm = client.calm()?;
    println!("Calm: {:.1}%", calm.probability * 100.0);
    Ok(())
}
