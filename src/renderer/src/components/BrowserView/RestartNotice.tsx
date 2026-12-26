import { Alert, Button } from '@mui/material';

interface RestartNoticeProps {
  onRestart: () => void;
  onLater: () => void;
}

// AI の WebView は画面の上に重なるため、ダイアログにすると隠れて見えない。
// Linux では WebView の上端を動かすと上の部分が描かれないことがあるので、表示領域の下に出す
export function RestartNotice({ onRestart, onLater }: RestartNoticeProps) {
  return (
    <Alert
      severity="info"
      sx={{ borderRadius: 0, alignItems: 'center' }}
      action={
        <>
          <Button color="inherit" size="small" onClick={onLater}>
            あとで
          </Button>
          <Button
            variant="contained"
            size="small"
            sx={{ ml: 1 }}
            onClick={onRestart}
          >
            再起動
          </Button>
        </>
      }
    >
      再起動すると、より安定して使えます。チェックを入れた AI
      を、左から5個まで読み込みます。
      <br />
      書きかけの文章と、ターミナルで実行中のものは消えます。
    </Alert>
  );
}
