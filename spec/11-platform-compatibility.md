# 11 — Platform Compatibility

## 1. Release strategy

Windows is the initial target to reduce implementation variables and prove the product's core collection workflow. Linux is a planned follow-on platform.

Do not claim a platform is supported until installation, collection/import, persistence, UI and shutdown have been tested on it.

## 2. Windows

Declared MVP target (2026-11-28): Windows 11 x64, version 23H2 or later, Home and Pro editions. Windows 10 is not supported. The development machine runs build 26300 (a preview build); support claims also require a test on a GA build.

Verify:
- supported Windows versions and editions;
- installation format;
- event source availability;
- permissions;
- source configuration;
- startup and shutdown;
- event log access;
- path and database location;
- upgrade behavior;
- clean uninstall.

Do not assume all Windows installations have identical DNS logging configuration.

## 3. Linux

Later investigate and test:
- systemd-resolved;
- NetworkManager;
- dnsmasq;
- distribution-specific resolver configurations;
- user/group permissions;
- package formats;
- desktop integration;
- Wayland/X11 behavior where relevant.

Do not create a universal Linux collector by assuming all distributions use the same resolver.

## 4. Platform abstraction

Keep platform-specific collection behind source adapters. Shared history, database, analytics and UI behavior should remain platform-neutral where practical.

## 5. Packaging

For each supported platform:
- produce a signed or appropriately verifiable installer where feasible;
- document installation requirements;
- document required permissions;
- test upgrade and uninstall;
- avoid bundling unnecessary runtime components;
- include a version and build identifier.

## 6. Compatibility matrix

Maintain a tested matrix with:
- OS version;
- architecture;
- collection source;
- permission level;
- install format;
- test date;
- known limitations;
- pass/fail status.
