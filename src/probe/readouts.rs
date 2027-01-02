//! The platform readouts, each built once on first use.

use std::sync::OnceLock;

use tracing::debug_span;

use crate::readout::{
    BatteryReadout, GeneralReadout, KernelReadout, MemoryReadout, NetworkReadout, PackageReadout,
    ProductReadout,
};

pub fn battery_readout() -> &'static BatteryReadout {
    use crate::readout::traits::BatteryReadout as _;
    static COMPUTATION: OnceLock<BatteryReadout> = OnceLock::new();
    COMPUTATION.get_or_init(|| {
        let _span = debug_span!("init_readout", kind = "battery").entered();
        BatteryReadout::new()
    })
}

pub fn kernel_readout() -> &'static KernelReadout {
    use crate::readout::traits::KernelReadout as _;
    static COMPUTATION: OnceLock<KernelReadout> = OnceLock::new();
    COMPUTATION.get_or_init(|| {
        let _span = debug_span!("init_readout", kind = "kernel").entered();
        KernelReadout::new()
    })
}

pub fn memory_readout() -> &'static MemoryReadout {
    use crate::readout::traits::MemoryReadout as _;
    static COMPUTATION: OnceLock<MemoryReadout> = OnceLock::new();
    COMPUTATION.get_or_init(|| {
        let _span = debug_span!("init_readout", kind = "memory").entered();
        MemoryReadout::new()
    })
}

pub fn general_readout() -> &'static GeneralReadout {
    use crate::readout::traits::GeneralReadout as _;
    static COMPUTATION: OnceLock<GeneralReadout> = OnceLock::new();
    COMPUTATION.get_or_init(|| {
        let _span = debug_span!("init_readout", kind = "general").entered();
        GeneralReadout::new()
    })
}

pub fn product_readout() -> &'static ProductReadout {
    use crate::readout::traits::ProductReadout as _;
    static COMPUTATION: OnceLock<ProductReadout> = OnceLock::new();
    COMPUTATION.get_or_init(|| {
        let _span = debug_span!("init_readout", kind = "product").entered();
        ProductReadout::new()
    })
}

pub fn package_readout() -> &'static PackageReadout {
    use crate::readout::traits::PackageReadout as _;
    static COMPUTATION: OnceLock<PackageReadout> = OnceLock::new();
    COMPUTATION.get_or_init(|| {
        let _span = debug_span!("init_readout", kind = "package").entered();
        PackageReadout::new()
    })
}

pub fn network_readout() -> &'static NetworkReadout {
    use crate::readout::traits::NetworkReadout as _;
    static COMPUTATION: OnceLock<NetworkReadout> = OnceLock::new();
    COMPUTATION.get_or_init(|| {
        let _span = debug_span!("init_readout", kind = "network").entered();
        NetworkReadout::new()
    })
}
