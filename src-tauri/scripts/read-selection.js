// 選択中の文章を読むだけ。ページの内容、選択、クリップボードは変えない。
(function () {
  function read(doc) {
    var selection = doc.getSelection && doc.getSelection();
    var text = selection ? String(selection) : '';
    if (text.trim()) return text;
    // 複数行の入力欄の中の選択は、getSelection では読めないことがある。
    // パスワードを拾わないよう、1 行の入力欄は対象にしない
    var active = doc.activeElement;
    if (active && active.tagName === 'TEXTAREA') {
      text = active.value.slice(active.selectionStart, active.selectionEnd);
      if (text.trim()) return text;
    }
    // 別サイトの枠の中は、ブラウザの決まりで読めない
    var frames = doc.querySelectorAll('iframe');
    for (var i = 0; i < frames.length; i++) {
      try {
        text = frames[i].contentDocument ? read(frames[i].contentDocument) : '';
      } catch (e) {
        text = '';
      }
      if (text) return text;
    }
    return '';
  }
  return read(document);
})()
