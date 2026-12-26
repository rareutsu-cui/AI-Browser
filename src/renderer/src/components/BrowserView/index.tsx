import { forwardRef, useCallback, useEffect, useMemo, useState } from 'react';
import { Box } from '@mui/material';

import { BROWSERS } from '../../constants/browsers';
import { appBridge } from '../../services/bridge';
import { useBrowserLoadingStore } from '../../stores/useBrowserLoadingStore';
import { ContentArea } from './ContentArea';
import { RestartNotice } from './RestartNotice';
import { TabBar } from './TabBar';
import { UrlBar } from './UrlBar';

import type { Tab } from '../../types/tab.types';

interface BrowserViewProps {
  tabs: Tab[];
  activeTabId: string | null;
  isTerminalActive: boolean;
  visibleTabs: Tab[];
  isInitialized: boolean;
  onTabChange: (tabId: string) => void;
  onToggleTabEnabled: (tabId: string) => void;
  onTabReorder: (tabId: string, newOrder: number) => void;
}

export const BrowserView = forwardRef<HTMLDivElement, BrowserViewProps>(
  (
    {
      tabs,
      activeTabId,
      isTerminalActive,
      visibleTabs,
      isInitialized,
      onTabChange,
      onToggleTabEnabled,
      onTabReorder,
    },
    ref,
  ) => {
    const [browserUrls, setBrowserUrls] = useState<string[]>([]);
    const [isEditingBrowserShow, setIsEditingBrowserShow] = useState(false);
    // 起動後にチェックを入れた AI。読み込まれるか「あとで」を押すまで再起動を案内する
    const [newlyEnabledIds, setNewlyEnabledIds] = useState<string[]>([]);
    const needsRestart = useBrowserLoadingStore((s) =>
      newlyEnabledIds.some((id) => !s.loadedBrowserIds.includes(id)),
    );

    // 現在のブラウザURLまたはターミナル名
    const currentBrowserUrl = useMemo(() => {
      const activeTab = visibleTabs.find((tab) => tab.id === activeTabId);
      if (!activeTab) return '';

      // ターミナルタブの場合はターミナル名を表示
      if (activeTab.type === 'terminal') {
        return activeTab.label;
      }

      // ブラウザタブの場合はURLを表示
      const browserIndex = BROWSERS.findIndex((b) => b.id === activeTab.id);
      return browserUrls[browserIndex] || '';
    }, [browserUrls, visibleTabs, activeTabId]);

    // タブが切り替わったときの処理
    const handleBrowserTabChange = useCallback(
      (_: React.SyntheticEvent, newValue: number) => {
        const tab = visibleTabs[newValue];
        if (tab) {
          onTabChange(tab.id);
        }
      },
      [visibleTabs, onTabChange],
    );

    // 編集モードの切り替え
    const handleToggleEditMode = useCallback(() => {
      setIsEditingBrowserShow(!isEditingBrowserShow);
    }, [isEditingBrowserShow]);

    const handleToggleTabEnabled = useCallback(
      (tabId: string) => {
        const tab = tabs.find((t) => t.id === tabId);
        if (tab?.type === 'browser') {
          setNewlyEnabledIds((ids) =>
            tab.enabled ? ids.filter((id) => id !== tabId) : [...ids, tabId],
          );
        }
        onToggleTabEnabled(tabId);
      },
      [tabs, onToggleTabEnabled],
    );

    // ブラウザのURL状態を監視
    useEffect(() => {
      appBridge.onUpdateUrls((newUrls) => {
        setBrowserUrls(newUrls);
      });

      return () => {
        appBridge.removeUpdateUrlsListener();
      };
    }, []);

    return (
      <Box sx={{
        height: '100%',
        display: 'flex',
        flexDirection: 'column',
        overflow: 'hidden',
      }}>
        <TabBar
          isInitialized={isInitialized}
          visibleTabs={
            isEditingBrowserShow
              ? [...tabs].sort((a, b) => a.order - b.order)
              : visibleTabs
          }
          activeTabId={activeTabId}
          isEditingBrowserShow={isEditingBrowserShow}
          onTabChange={handleBrowserTabChange}
          onToggleEditMode={handleToggleEditMode}
          onToggleTabEnabled={handleToggleTabEnabled}
          onTabReorder={onTabReorder}
        />

        <UrlBar
          browserUrl={currentBrowserUrl}
          isTerminalActive={isTerminalActive}
          activeTabId={activeTabId}
        />

        <ContentArea
          ref={ref}
          isTerminalActive={isTerminalActive}
          activeTabId={activeTabId}
          tabs={tabs}
        />

        {needsRestart && !isEditingBrowserShow && (
          <RestartNotice
            onRestart={() => appBridge.restartApp()}
            onLater={() => setNewlyEnabledIds([])}
          />
        )}
      </Box>
    );
  },
);

BrowserView.displayName = 'BrowserView';
