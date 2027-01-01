// Written by savannah/icons/make.py.

pub const SUN: &str = "M256 213H512V256H555V299H597V555H555V597H512V640H256V597H213V555H171V299H213V256H256Z";
pub const BACK: &str = "M725 512H896V555H1024V597H1067V640H1109V725H1152V896H1109V853H1067V811H981V853H853V896H555V853H427V811H341V768H299V725H427V683H512V640H555V597H640V555H725Z";
pub const FRONT: &str = "M-43 725H213V768H341V811H427V853H555V896H853V853H981V811H1067V853H1109V896H1152V939H1109V981H1067V1024H1024V1067H939V1109H85V1067H0V1024H-43V981H-85V896H-128V811H-85V768H-43Z";
/// The corner and the side of the square the whole mark stands in.
pub const MARK: [i32; 3] = [-128, 21, 1280];
/// Where each part starts and ends, from the top.
pub const SUN_REACH: [i32; 2] = [213, 640];
pub const BACK_REACH: [i32; 2] = [512, 896];
pub const FRONT_REACH: [i32; 2] = [725, 1109];
/// The plate, the dune behind, the dune in front and the sun, from top to bottom, by day and by night.
pub const DAY: [[u32; 2]; 4] = [[0xffeb94, 0xffb340], [0xe8923a, 0xc4642a], [0xa04a1e, 0x6a2a10], [0xff9a3c, 0xf0502c]];
pub const NIGHT: [[u32; 2]; 4] = [[0x2a1c10, 0x130c07], [0xdc9550, 0xa8622e], [0x8a2c04, 0x4a1402], [0xffe27a, 0xff9838]];
