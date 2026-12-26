import { useCallback } from 'react';

// 独自ビルドなので、本家ではなくこのリポジトリのリリースを見る
const repoUrl =
  'https://api.github.com/repos/rareutsu-cui/AI-Browser/releases/latest';

export interface ReleaseAsset {
  name: string;
  browserDownloadUrl: string;
  size: number;
}

export interface UpdateInfo {
  latestVersion: string;
  releasePageUrl: string;
  releaseBody: string;
  releaseAssets: ReleaseAsset[];
}

// 独自版の改訂番号（v2.0.4-linux.3.1 の 3.1）。リリースごとに上げる。
// 細かい更新 v2.0.4-linux.3.1-001 は '3.1.1' と書く。
// アプリのバージョンは 2.0.4 のままなので、ここで区別する
export const LINUX_REVISION = '3.1.1';

// タグ v2.0.4-linux.3.1 を 2.0.4.3.1 に、v2.0.4-linux.3.1-001 を 2.0.4.3.1.1 にして比べる。読めないタグは null
export const versionFromTag = (tag: string): string | null => {
  const match =
    /^v?(\d+\.\d+\.\d+)(?:-linux\.(\d+(?:\.\d+)?)(?:-(\d{3}))?)?$/.exec(tag);
  return match
    ? `${match[1]}.${match[2] ?? 0}${match[3] ? `.${Number(match[3])}` : ''}`
    : null;
};

// バージョン番号を比較する関数
export const compareVersions = (version1: string, version2: string): number => {
  const v1Parts = version1.split('.').map(Number);
  const v2Parts = version2.split('.').map(Number);

  for (let i = 0; i < Math.max(v1Parts.length, v2Parts.length); i++) {
    const v1Part = v1Parts[i] || 0;
    const v2Part = v2Parts[i] || 0;

    if (v1Part > v2Part) return 1;
    if (v1Part < v2Part) return -1;
  }

  return 0;
};

export const useCheckForUpdates = () => {
  const checkForUpdates = useCallback(
    async (currentVersion: string | null): Promise<UpdateInfo | null> => {
      try {
        if (!currentVersion) {
          console.error('バージョン情報が見つかりません');
          return null;
        }
        const response = await fetch(repoUrl);
        const data = response.ok ? await response.json() : null;
        const latest = versionFromTag(data?.tag_name ?? '');
        if (!latest) {
          console.error('リリース情報を取得できませんでした');
          return null;
        }

        if (
          compareVersions(latest, `${currentVersion}.${LINUX_REVISION}`) > 0
        ) {
          const latestVersion = data.tag_name.replace(/^v/, '');
          const releasePageUrl = data.html_url;
          const releaseBody = data.body ?? '';
          const releaseAssets: ReleaseAsset[] = (data.assets ?? []).map(
            (asset: {
              name: string;
              browser_download_url: string;
              size: number;
            }) => ({
              name: asset.name,
              browserDownloadUrl: asset.browser_download_url,
              size: asset.size,
            }),
          );
          return { latestVersion, releasePageUrl, releaseBody, releaseAssets };
        }
        console.log('最新バージョンです');
        return null;
      } catch (error) {
        console.error('更新のチェック中にエラーが発生しました:', error);
        return null;
      }
    },
    [],
  );

  return checkForUpdates;
};
