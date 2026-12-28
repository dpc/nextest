// Copyright (c) The nextest Contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Helper functions for user configuration resolution.

use super::elements::{
    CompiledRecordOverride, CompiledUiOverride, DefaultUiConfig, PagerSetting, PaginateSetting,
    RecordOverrideData, UiOverrideData,
};
#[cfg(test)]
use super::imp::DefaultUserConfig;
use std::env;
use target_spec::Platform;
#[cfg(test)]
use target_spec::TargetSpec;

/// The environment variables that control pagination.
#[derive(Default)]
pub(super) struct PagerEnvironment {
    /// Nextest-specific pager override, if valid.
    nextest_pager: Option<PagerSetting>,
    /// Whether an agent is running this command.
    ai_agent: bool,
}

impl PagerEnvironment {
    /// Reads the pager override and checks for the presence of `AI_AGENT`.
    pub(super) fn from_env() -> Self {
        Self {
            nextest_pager: env::var("NEXTEST_PAGER")
                .ok()
                .as_deref()
                .and_then(PagerSetting::from_env_value),
            ai_agent: env::var_os("AI_AGENT").is_some(),
        }
    }

    /// Resolves pagination settings for early help and fully parsed commands.
    pub(super) fn resolve(
        &self,
        defaults: &DefaultUiConfig,
        default_overrides: &[CompiledUiOverride],
        user_pager: Option<&PagerSetting>,
        user_paginate: Option<&PaginateSetting>,
        user_overrides: &[CompiledUiOverride],
        build_target: &Platform,
    ) -> (PagerSetting, PaginateSetting) {
        if let Some(pager) = &self.nextest_pager {
            return (pager.clone(), PaginateSetting::Auto);
        }

        // Unlike other UI settings, an explicit pager takes precedence over
        // platform defaults (such as the builtin pager on Windows).
        let pager = user_overrides
            .iter()
            .filter(|entry| entry.matches(build_target))
            .find_map(|entry| entry.data().pager())
            .or(user_pager)
            .cloned()
            .unwrap_or_else(|| {
                resolve_ui_setting(
                    &defaults.pager,
                    default_overrides,
                    None,
                    &[],
                    build_target,
                    UiOverrideData::pager,
                )
            });

        let paginate = if self.ai_agent {
            PaginateSetting::Never
        } else {
            resolve_ui_setting(
                &defaults.paginate,
                default_overrides,
                user_paginate,
                user_overrides,
                build_target,
                UiOverrideData::paginate,
            )
        };
        (pager, paginate)
    }
}

/// Resolves a single setting using the standard priority order.
pub(crate) fn resolve_ui_setting<T: Clone>(
    default_value: &T,
    default_overrides: &[CompiledUiOverride],
    user_value: Option<&T>,
    user_overrides: &[CompiledUiOverride],
    build_target: &Platform,
    get_override: impl Fn(&UiOverrideData) -> Option<&T>,
) -> T {
    // 1. User overrides (first match).
    for override_ in user_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 2. Default overrides (first match).
    for override_ in default_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 3. User base config.
    if let Some(v) = user_value {
        return v.clone();
    }

    // 4. Default base config.
    default_value.clone()
}

/// Resolves a single record setting using the standard priority order.
pub(crate) fn resolve_record_setting<T: Clone>(
    default_value: &T,
    default_overrides: &[CompiledRecordOverride],
    user_value: Option<&T>,
    user_overrides: &[CompiledRecordOverride],
    build_target: &Platform,
    get_override: impl Fn(&RecordOverrideData) -> Option<&T>,
) -> T {
    // 1. User overrides (first match).
    for override_ in user_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 2. Default overrides (first match).
    for override_ in default_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 3. User base config.
    if let Some(v) = user_value {
        return v.clone();
    }

    // 4. Default base config.
    default_value.clone()
}

#[test]
fn test_pager_precedence() {
    use PaginateSetting::{Auto, Never};

    let config = DefaultUserConfig::from_embedded();
    let build_target = Platform::build_target().unwrap();
    let user_pager = PagerSetting::from_env_value("user-pager").unwrap();
    let make_override = |platform, pager| {
        CompiledUiOverride::new(
            TargetSpec::new(platform).unwrap(),
            toml::from_str(&format!("pager = {pager:?}")).unwrap(),
        )
    };
    let platform_defaults = [make_override("cfg(all())", ":builtin")];
    let user_overrides = [
        make_override("cfg(any())", "non-matching"),
        make_override("cfg(all())", "override"),
    ];
    let cases = [
        (
            Some(r#"nextest-pager "two words""#),
            true,
            Some(&user_pager),
            Some(&Never),
            &user_overrides[..],
            r#"nextest-pager "two words""#,
            Auto,
        ),
        (
            None,
            true,
            Some(&user_pager),
            Some(&Auto),
            &user_overrides[..],
            "override",
            Never,
        ),
        (
            None,
            false,
            Some(&user_pager),
            Some(&Never),
            &user_overrides[..],
            "override",
            Never,
        ),
        (
            None,
            false,
            Some(&user_pager),
            None,
            &[],
            "user-pager",
            Auto,
        ),
        (Some(" "), true, None, None, &[], ":builtin", Never),
        (Some("'"), false, None, None, &[], ":builtin", Auto),
        (None, false, None, None, &[], ":builtin", Auto),
    ];
    for (nextest_pager, ai_agent, user_pager, user_paginate, overrides, command, paginate) in cases
    {
        let env = PagerEnvironment {
            nextest_pager: nextest_pager.and_then(PagerSetting::from_env_value),
            ai_agent,
        };
        let actual = env.resolve(
            &config.ui,
            &platform_defaults,
            user_pager,
            user_paginate,
            overrides,
            &build_target,
        );
        let expected: toml::Table = toml::from_str(&format!("pager = {command:?}")).unwrap();
        let expected_pager: PagerSetting = expected["pager"].clone().try_into().unwrap();
        assert_eq!(
            actual,
            (expected_pager, paginate),
            "NEXTEST_PAGER={nextest_pager:?}, AI_AGENT present={ai_agent}, user pager={user_pager:?}, user paginate={user_paginate:?}"
        );
    }
}
