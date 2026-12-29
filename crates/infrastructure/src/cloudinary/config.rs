use secrecy::SecretString;

#[derive(Debug, Clone)]
pub struct CloudinaryConfig {
    pub cloud_name: String,
    pub api_key: String,
    pub api_secret: SecretString,
    pub api_base_url: String,
    pub wall_named_transform: String,
}

impl CloudinaryConfig {
    pub fn new(cloud_name: String, api_key: String, api_secret: SecretString) -> Self {
        Self {
            cloud_name,
            api_key,
            api_secret,
            api_base_url: "https://api.cloudinary.com/v1_1".to_owned(),
            wall_named_transform: "t_rr_wall_thumb".to_owned(),
        }
    }
}
