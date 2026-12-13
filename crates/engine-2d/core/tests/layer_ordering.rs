use splash2d_core::{
    engine::{geometry::entity_store::EntityRegistry, render::render_graph::RenderGraph},
    math::coords::NormVector,
};

#[test]
fn test_default_layer_is_zero() {
    let mut registry = EntityRegistry::new();
    let s0 = registry.add(NormVector::default(), NormVector::default());
    let s1 = registry.add(NormVector::default(), NormVector::default());

    assert_eq!(registry.layer(s0), 0);
    assert_eq!(registry.layer(s1), 0);
    assert_eq!(
        registry.layer(9999),
        0,
        "Non-existent entity defaults to layer 0"
    );
}

#[test]
fn test_set_layer_updates_layer_and_version() {
    let mut registry = EntityRegistry::new();
    let s0 = registry.add(NormVector::default(), NormVector::default());
    let initial_version = registry.version;

    registry.set_layer(s0, 2);
    assert_eq!(registry.layer(s0), 2);
    assert!(
        registry.version > initial_version,
        "set_layer must advance registry version"
    );
}

#[test]
fn test_layer_ordered_entities_preserves_internal_order() {
    let mut registry = EntityRegistry::new();

    // Spawn 5 shapes
    let s0 = registry.add(NormVector::default(), NormVector::default()); // default Layer 0 (Atmosphere)
    let s1 = registry.add(NormVector::default(), NormVector::default()); // Layer 2 (Glass Bar 1)
    let s2 = registry.add(NormVector::default(), NormVector::default()); // Layer 1 (Chart Card)
    let s3 = registry.add(NormVector::default(), NormVector::default()); // Layer 2 (Glass Bar 2)
    let s4 = registry.add(NormVector::default(), NormVector::default()); // Layer 1 (Gridlines)

    registry.set_layer(s1, 2);
    registry.set_layer(s2, 1);
    registry.set_layer(s3, 2);
    registry.set_layer(s4, 1);

    let ordered = registry.layer_ordered_entities();

    // Layer 0: s0
    // Layer 1: s2, s4 (in creation order)
    // Layer 2: s1, s3 (in creation order)
    assert_eq!(ordered, vec![s0, s2, s4, s1, s3]);
}

#[test]
fn test_render_graph_partitions_discrete_layers() {
    let mut registry = EntityRegistry::new();

    let s0 = registry.add(NormVector::default(), NormVector::default()); // Layer 0
    assert_eq!(registry.layer(s0), 0);
    let s1 = registry.add(NormVector::default(), NormVector::default()); // Layer 1
    let s2 = registry.add(NormVector::default(), NormVector::default()); // Layer 1
    let s3 = registry.add(NormVector::default(), NormVector::default()); // Layer 2

    registry.set_layer(s1, 1);
    registry.set_layer(s2, 1);
    registry.set_layer(s3, 2);

    let mut graph = RenderGraph::new();
    graph.build(&registry);

    // Each layer transition must create distinct LayerType segments
    assert!(!graph.layers.is_empty(), "RenderGraph must build layers");

    // All shape IDs within each segment must match that segment's layer
    for layer_segment in &graph.layers {
        let seg_layer = layer_segment.layer();
        for &shape_id in layer_segment.shape_ids() {
            assert_eq!(
                registry.layer(shape_id),
                seg_layer,
                "Shape {} layer must match LayerType segment layer {}",
                shape_id,
                seg_layer
            );
        }
    }

    // Verify ordering across segments: Layer 0, then Layer 1, then Layer 2
    let layer_tags: Vec<u16> = graph.layers.iter().map(|l| l.layer()).collect();
    assert!(
        layer_tags.windows(2).all(|w| w[0] <= w[1]),
        "Segments must be in ascending layer order"
    );
}

#[test]
fn test_dynamic_layer_modification_rebuilds_graph() {
    let mut registry = EntityRegistry::new();

    let s0 = registry.add(NormVector::default(), NormVector::default()); // Layer 0
    assert_eq!(registry.layer(s0), 0);
    let s1 = registry.add(NormVector::default(), NormVector::default()); // Initially Layer 2
    registry.set_layer(s1, 2);

    let mut graph = RenderGraph::new();
    graph.build(&registry);

    assert_eq!(registry.layer_ordered_entities(), vec![s0, s1]);

    // Move s1 to Layer 0
    registry.set_layer(s1, 0);
    assert_eq!(registry.layer(s1), 0);

    // Rebuild graph
    graph.build(&registry);
    let ordered = registry.layer_ordered_entities();
    assert_eq!(
        ordered,
        vec![s0, s1],
        "s0 and s1 both on Layer 0 in creation order"
    );

    for layer_segment in &graph.layers {
        assert_eq!(
            layer_segment.layer(),
            0,
            "All segments should now be on Layer 0"
        );
    }
}
