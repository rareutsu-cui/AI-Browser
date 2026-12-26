**新しい版があります：[2.0.4-3.1-003 コピー診断版＆リソース軽減版](https://github.com/rareutsu-cui/AI-Browser/releases/tag/v2.0.4-linux.3.1-003)**

**ボランティア向けのテスト版です。普段使いには、通常版をお使いください。**

Linux 版の AI-Browser は、コピー、貼り付け、文字入力のまわりに、まだ不安が残っています。とくに、AI の画面で「コピー」ボタンを押しても、コピーに失敗することがあります。その原因を調べるための版です。

## お願い

この版を使ってくださる方は、気づいたことの投稿にご協力ください。「問題なく使えた」という報告も助かります。投稿は任意です。

- 投稿先：[Issues](https://github.com/rareutsu-cui/AI-Browser/issues/new)
- 投稿の文面と試していただきたいこと：[コピー診断版の説明](https://github.com/rareutsu-cui/AI-Browser/blob/feature/chatgpt-send-diagnostics/docs/nightly-copy-diag.md)

投稿は誰でも読めます。会話の本文、個人情報、パスワード、API キーは書かないでください。

## 記録される内容

コピーの成否、エラーの種類、かかった時間、日時、AI サービスの名前などを、お使いの PC に記録します。アプリが外部へ送ることはありません。会話の本文、コピーした内容、URL、認証情報は記録しません。貼り付けと文字入力の不具合は自動では記録されないので、投稿で教えていただく必要があります。

## 確認したこと

- GitHub Actions の Ubuntu 24.04 環境で、画面側のテスト 22 件、Rust のテスト 19 件、deb の作成に成功しました。
- **この版の実機での動作は未確認です。** ひとつ前のコピー診断版は、Ubuntu 26.04（Cinnamon）の実機で使っています。

## 使い方

通常版とは別のアプリとして入ります。設定もログインも別です。同時に開くとメモリを多く使うので、どちらか一方を閉じて使ってください。

```bash
sha256sum -c SHA256SUMS
sudo apt install ./AI-Browser-Copy-Diag_2.0.4_amd64.deb
```

削除するときは `sudo apt remove ai-browser-copy-diag` を実行します。

## ソース

- ソースコミット：5948a699d2a01d3559ac83a15f057a726adc2469
- ビルド：https://github.com/rareutsu-cui/AI-Browser/actions/runs/51896282020

本家 v2.0.3 を基にした非公式版です。原著作権表示と MIT ライセンスを保持しています。
