//! Everything needed to actually run Minecraft: Java detection, offline login,
//! downloading the game, building the launch command and starting the process.
pub mod account;
pub mod authlib;
pub mod install;
pub mod java;
pub mod launch;
pub mod logging;
pub mod settings;

pub use account::Account;
pub use install::{InstallProgress, InstallStatus, Launcher, LaunchProfile, ProgressFn};
pub use java::JavaInstall;
pub use settings::InstanceSettings;
