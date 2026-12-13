use splash_common::gfx::{get_font_cache, FontCache};

#[test]
fn test_font_cache_operations() {
    let mut cache = FontCache::new();
    assert!(cache.is_empty());
    assert_eq!(cache.len(), 0);
    assert!(!cache.has_font_buffer("Roboto"));
    assert_eq!(cache.get_font_buffer("Roboto"), None);

    // Add font buffer
    let roboto_bytes = vec![0x00, 0x01, 0x00, 0x00, 0x00, 0x0c];
    cache.add_font_buffer("Roboto".to_string(), roboto_bytes.clone());

    assert!(!cache.is_empty());
    assert_eq!(cache.len(), 1);
    assert!(cache.has_font_buffer("Roboto"));
    assert_eq!(cache.get_font_buffer("Roboto"), Some(&roboto_bytes));

    // Duplicate add should be a no-op
    cache.add_font_buffer("Roboto".to_string(), vec![0xff, 0xff]);
    assert_eq!(cache.get_font_buffer("Roboto"), Some(&roboto_bytes));
    assert_eq!(cache.len(), 1);

    // Add second font
    let opensans_bytes = vec![0x74, 0x72, 0x75, 0x65];
    cache.add_font_buffer("OpenSans".to_string(), opensans_bytes.clone());
    assert_eq!(cache.len(), 2);
    assert!(cache.has_font_buffer("OpenSans"));
    assert_eq!(cache.get_font_buffer("OpenSans"), Some(&opensans_bytes));

    // Remove font
    cache.remove_font_buffer("Roboto");
    assert!(!cache.has_font_buffer("Roboto"));
    assert_eq!(cache.get_font_buffer("Roboto"), None);
    assert_eq!(cache.len(), 1);

    // Remove non-existent font does not panic
    cache.remove_font_buffer("NonExistent");
    assert_eq!(cache.len(), 1);

    // Clear
    cache.clear();
    assert!(cache.is_empty());
    assert_eq!(cache.len(), 0);
    assert!(!cache.has_font_buffer("OpenSans"));
}

#[test]
fn test_global_font_cache_singleton() {
    let cache_lock = get_font_cache();
    let font_bytes = vec![0x01, 0x02, 0x03];

    {
        let mut cache = cache_lock.lock().unwrap();
        cache.add_font_buffer("GlobalTestFont".to_string(), font_bytes.clone());
        assert!(cache.has_font_buffer("GlobalTestFont"));
    }

    {
        let mut cache = cache_lock.lock().unwrap();
        assert_eq!(cache.get_font_buffer("GlobalTestFont"), Some(&font_bytes));
        cache.remove_font_buffer("GlobalTestFont");
        assert!(!cache.has_font_buffer("GlobalTestFont"));
    }
}
