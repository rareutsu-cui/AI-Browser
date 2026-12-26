import { forwardRef } from 'react';
import { ReplayOutlined } from '@mui/icons-material';
import { Box, Button, Typography } from '@mui/material';

import { appBridge } from '../../services/bridge';
import { useBrowserLoadingStore } from '../../stores/useBrowserLoadingStore';
import { TerminalView } from '../TerminalView';

import type { Tab } from '../../types/tab.types';

interface ContentAreaProps {
  isTerminalActive: boolean;
  activeTabId: string | null;
  tabs: Tab[];
}

export const ContentArea = forwardRef<HTMLDivElement, ContentAreaProps>(
  ({ isTerminalActive, activeTabId, tabs }, ref) => {
    const activeBrowser = tabs.find(
      (tab) => tab.id === activeTabId && tab.type === 'browser',
    );
    const isLoaded = useBrowserLoadingStore((s) =>
      s.loadedBrowserIds.includes(activeTabId ?? ''),
    );

    return (
      <Box
        sx={{
          flex: 1,
          minHeight: 0,
          overflow: 'hidden',
          textAlign: isTerminalActive ? 'left' : 'center',
          position: 'relative',
        }}
        ref={ref}
      >
        {/* ブラウザビュー表示エリア。読み込んだ AI の WebView がこの上に重なる。
            重なって見えなくても描き直しは続くので、動く表示を置かないこと */}
        <Box
          sx={{
            display: isTerminalActive ? 'none' : 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            justifyContent: 'center',
            gap: 2,
            height: '100%',
          }}
        >
          {activeBrowser && !isLoaded && (
            <>
              <Typography color="text.secondary">
                {activeBrowser.label} は休んでいます。「更新」を押すと読み込みます。
              </Typography>
              <Button
                variant="outlined"
                startIcon={<ReplayOutlined sx={{ transform: 'scaleX(-1)' }} />}
                onClick={() => appBridge.reloadCurrentView()}
              >
                更新
              </Button>
            </>
          )}
        </Box>

        {/* ターミナルビューを常にレンダリングし、表示/非表示をCSSで制御 */}
        {tabs
          .filter((tab) => tab.type === 'terminal')
          .map((terminal) => (
            <Box
              key={terminal.id}
              sx={{
                display:
                  isTerminalActive && activeTabId === terminal.id
                    ? 'flex'
                    : 'none',
                height: '100%',
                width: '100%',
                position: 'absolute',
                top: 0,
                left: 0,
                zIndex:
                  isTerminalActive && activeTabId === terminal.id ? 1 : -1,
              }}
            >
              <TerminalView
                terminalId={terminal.id}
                isVisible={isTerminalActive && activeTabId === terminal.id}
              />
            </Box>
          ))}
      </Box>
    );
  },
);

ContentArea.displayName = 'ContentArea';
