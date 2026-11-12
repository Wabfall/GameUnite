# Security Policy

## Supported versions

GameUnite is young: only the latest release (or `main`, before the first release) receives security fixes.

## Reporting a vulnerability

Please **do not open a public issue** for security problems. Report them privately through [GitHub Security Advisories](https://github.com/Wabfall/GameUnite/security/advisories/new).

Describe what you found, how to reproduce it and the impact you expect. You should get a first answer within a week.

## Scope

Areas that matter most:

- the `gu://` media protocol, and anything that would let the UI read files outside the library and media folders;
- command resolution and launching (`gu-launcher`), event scripts (`gu-events`) and the handling of ES-DE's `es_systems.xml` and `es_find_rules.xml`;
- the storage of scraper credentials (Windows Credential Manager) and the update channel.

GameUnite runs the commands defined by your ES-DE configuration and your own event scripts: a malicious `es_systems.xml` or script that you placed on your own machine is out of scope.
