//! Печать CRD YAML.

use kube::CustomResourceExt;
use ferron_gateway_api::{
    FerronGatewayConfig, FerronMigration, FerronObservability, FerronPolicy,
};

fn main() {
    let crds = [
        serde_yaml::to_string(&FerronGatewayConfig::crd()).unwrap(),
        serde_yaml::to_string(&FerronPolicy::crd()).unwrap(),
        serde_yaml::to_string(&FerronObservability::crd()).unwrap(),
        serde_yaml::to_string(&FerronMigration::crd()).unwrap(),
    ];
    print!("{}", crds.join("---\n"));
}
