//! 工作区多语言（i18n）后台加载、热重载与显示语言切换。

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use winc_l10n::LocaleStore;

use super::*;

struct Loaded {
    load: u64,
    root: PathBuf,
    store: Arc<LocaleStore>,
}

/// 窗口持有的多语言索引状态。
pub(crate) struct L10nState {
    /// 当前工作区已加载的译文索引（无多语言目录时为空）。
    pub(crate) store: Arc<LocaleStore>,
    /// 鼠标当前悬停的 `hits.l10n_hints` 下标；未悬停时为 `None`。
    pub(crate) hovered: Option<usize>,
    /// 后台加载序号，避免旧结果覆盖新工作区。
    loads: u64,
    results: (mpsc::Sender<Loaded>, mpsc::Receiver<Loaded>),
}

impl Default for L10nState {
    fn default() -> Self {
        Self {
            store: Arc::new(LocaleStore::default()),
            hovered: None,
            loads: 0,
            results: mpsc::channel(),
        }
    }
}

impl App {
    /// 多语言行内视觉替换功能是否开启（默认为开；未在 Winc 显式配置时遵循项目配置）。
    pub(crate) fn l10n_enabled(&self) -> bool {
        self.config
            .i18n_inline_hints
            .unwrap_or_else(|| self.l10n.store.config().enabled)
    }

    /// 后台重新扫描并加载当前工作区的多语言文件；未打开目录时清空。
    pub(in crate::app) fn reload_l10n(&mut self) {
        self.l10n.loads += 1;
        let load = self.l10n.loads;
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            if !self.l10n.store.is_empty() {
                self.l10n.store = Arc::new(LocaleStore::default());
                self.l10n.hovered = None;
                self.request_redraw();
            }
            return;
        };
        let preferred = self.config.i18n_display_language.clone();
        let sender = self.l10n.results.0.clone();
        self.spawn_then(UserEvent::L10nLoaded, move || {
            let store = Arc::new(LocaleStore::load(&root, preferred.as_deref()));
            let _ = sender.send(Loaded { load, root, store });
        });
    }

    /// 收取后台加载完成的多语言索引并刷新画面。
    pub(in crate::app) fn poll_l10n(&mut self) {
        while let Ok(loaded) = self.l10n.results.1.try_recv() {
            if loaded.load != self.l10n.loads {
                continue;
            }
            if self.editor.root() == Some(loaded.root.as_path()) {
                self.l10n.store = loaded.store;
                self.l10n.hovered = None;
                self.request_redraw();
            }
        }
    }

    /// 目录监视报告文件变化时，若涉及语言文件或项目配置则后台热重载。
    pub(in crate::app) fn l10n_changed(&mut self, rescan: bool, paths: &[PathBuf]) {
        let Some(root) = self.editor.root() else {
            return;
        };
        let affected = |path: &PathBuf| {
            self.l10n.store.affects_path(path)
                || *path == root.join(".vscode/settings.json")
                || *path == root.join(".winc/i18n.json")
        };
        if rescan || paths.iter().any(affected) {
            self.reload_l10n();
        }
    }

    /// 切换当前工作区行内译文的显示语言，并写入用户配置。
    pub(in crate::app) fn set_l10n_locale(&mut self, locale: &str) {
        let store = Arc::make_mut(&mut self.l10n.store);
        if store.set_active_locale(locale) {
            self.config.i18n_display_language = store.active_locale().map(str::to_owned);
            self.save_config();
            self.request_redraw();
        }
    }

    /// 根据鼠标位置更新多语言行内译文/缺失 key 的悬停命中。
    pub(in crate::app) fn update_l10n_hover(&mut self, x: f32, y: f32) {
        let hit = if self.hits.l10n_hints.is_empty()
            || !self.l10n_enabled()
            || self.overlays.context_menu.is_some()
            || self.settings.open
        {
            None
        } else {
            self.hits
                .l10n_hints
                .iter()
                .position(|(rect, _, _)| rect.contains(x, y))
        };
        if self.l10n.hovered != hit {
            self.l10n.hovered = hit;
            self.request_redraw();
        }
    }
}
