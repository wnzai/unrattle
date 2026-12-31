// Choose a single platform to exclude.
    #[cfg(not(unix, windows))]
    mod disk {}
