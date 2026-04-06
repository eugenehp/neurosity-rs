//! Example: connect and print device info.
use neurosity::prelude::*;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let device_id = std::env::var("NEUROSITY_DEVICE_ID").expect("Set NEUROSITY_DEVICE_ID");
    let email     = std::env::var("NEUROSITY_EMAIL").expect("Set NEUROSITY_EMAIL");
    let password  = std::env::var("NEUROSITY_PASSWORD").expect("Set NEUROSITY_PASSWORD");
    let mut client = NeurosityClient::new(&device_id);
    client.login(&Credentials { email, password })?;
    let info   = client.get_info()?;
    let status = client.get_status()?;
    println!("Device:    {} ({})", info.device_nickname, info.model_name);
    println!("Channels:  {},  Rate: {} Hz", info.channels, info.sampling_rate);
    println!("State:     {},  Battery: {:.0}%", status.state, status.battery);
    Ok(())
}
