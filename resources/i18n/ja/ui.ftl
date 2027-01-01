### status: draft
### 機械翻訳による下書きです。日本語を母語とする方による確認が必要です。

### アプリケーション

app-title = Logic Analyzer

### 状態とキャプチャ結果

status-idle = 待機中
status-capturing = キャプチャ中
status-saving = 保存中
status-loading = 読み込み中
status-cropping = データを削除中
status-closing = 終了しています
status-memory = { $used } / { $limit }
end-reason-completed = キャプチャ完了
end-reason-stopped = ユーザーが停止
end-reason-memory-limit = メモリ制限に到達
end-reason-disconnected = デバイスが切断されました
end-reason-device-error = デバイスエラー
end-reason-samples-lost = サンプルの欠落を伴って完了
end-reason-loaded = ファイルから読み込み
notice-device-removed = 選択したデバイス「{ $text }」は利用できなくなったため、既定のデバイスを選択しました。

### メニュー

menu-file = ファイル
menu-file-new = 新規キャプチャ
menu-file-close-tab = タブを閉じる
menu-file-quit = 終了
menu-capture = キャプチャ
menu-capture-start = 開始
menu-capture-stop = 停止
menu-capture-restart-device = デバイスを再起動
menu-capture-bootloader = ブートローダーで再起動
menu-capture-keep = 新しいタブに残す

### ツールバー、ビュー、ダイアログ

toolbar-device = デバイス
toolbar-rate = サンプルレート (Hz)
toolbar-rate-choice = サンプルレート
toolbar-seed = シード
toolbar-seed-random = ランダム
toolbar-profile = 信号
profile-sparse = まばら
profile-normal = 標準
profile-dense = 密
toolbar-start = 開始
toolbar-stop = 停止
status-simulated = シミュレーション
status-incomplete = 不完全
status-unsaved = 未保存の変更
view-no-capture = キャプチャはまだありません。デバイスを選択して「開始」を押してください。
view-empty = キャプチャにサンプルがありません。
view-cannot-draw = 信号を描画できません。
channel-default = チャンネル { $number }
# The short mark of the lane of a virtual channel that is too low for its identifier under the name.
lane-virtual = 仮想
dialog-unsaved-title = 未保存のキャプチャ
dialog-unsaved-body = キャプチャは保存されていません。どうしますか?
dialog-save = 保存
dialog-discard = 破棄
dialog-cancel = キャンセル

### 表示とチャンネル

menu-view = 表示
menu-view-zoom-in = 拡大
menu-view-zoom-out = 縮小
menu-view-fit = 全体を表示
menu-view-start = 先頭へ
menu-view-end = 末尾へ
menu-view-pan-left = 左へ移動
menu-view-pan-right = 右へ移動
menu-view-page-left = 前のページ
menu-view-page-right = 次のページ
menu-capture-follow = 最新データを追従
channel-reset = リセット

### メッセージ

notice-dismiss = 閉じる
notice-dismiss-all = すべて閉じる
notice-log = ログの場所を表示
notice-list = メッセージ
menu-help = ヘルプ
menu-help-log = ログの場所を表示

### マーカーと測定

menu-markers = マーカー
menu-markers-place-single = 単一マーカーを置く
menu-markers-place-pair = ペアマーカーを置く
menu-markers-cancel = 配置をキャンセル
menu-markers-previous = 前のマーカー
menu-markers-next = 次のマーカー
menu-markers-remove = マーカーを削除
menu-markers-remove-all = すべてのマーカーを削除
menu-markers-snap = エッジに吸着
panel-markers = マーカー
marker-single-add = 単一マーカー
marker-pair-add = ペアマーカー
marker-empty = マーカーはありません。上のボタンで追加します。
marker-placing-single = クリックしてマーカーを置きます。Esc で中止します。
marker-placing-pair-first = クリックしてペアの最初の端を置きます。Esc で中止します。
marker-placing-pair-second = クリックして 2 つ目の端を置きます。Esc で中止します。
marker-zoomed-in = エッジを探すために拡大しました。クリックまたは Esc で元の表示に戻ります。
marker-limit = マーカーは最大 64 個です。追加するには 1 つ削除してください。
marker-delete = 削除
marker-comment = コメント
marker-make-pair = ペアにする
marker-join-hint = 2つ目の単独マーカーをクリックします。Esc で取り消し。
marker-action-origin = ここから時間を数える
marker-action-origin-reset = 時間は先頭から数える
marker-action-cut-left = 左側のデータを削除
marker-action-cut-right = 右側のデータを削除
marker-action-scroll = ここへ移動
marker-action-trim = ペアに切り詰める
marker-action-fit = 表示をペアに合わせる
marker-action-split = 2 つの単一マーカーに変換
marker-cut-disabled-running = キャプチャ中は使えません
marker-cut-disabled-nothing = その側に削除するデータはありません
marker-cut-pair-removed = 端が 1 つしか残らないペアを削除しました: { $text }。
dialog-crop-title = データを削除しますか？
dialog-crop-left-body = マーカーの左側のデータを削除します: { $lost }（{ $percent }%）。残りは { $kept } です。この操作は元に戻せません。
dialog-crop-right-body = マーカーの右側のデータを削除します: { $lost }（{ $percent }%）。残りは { $kept } です。この操作は元に戻せません。
dialog-crop-pair-body = ペアの両端の間のデータだけを残します: { $kept }。{ $lost }（{ $percent }%）を削除します。この操作は元に戻せません。
dialog-crop-confirm = 削除
dialog-cropping = データを削除中
marker-colour-0 = 赤
marker-colour-1 = アンバー
marker-colour-2 = 緑
marker-colour-3 = ティール
marker-colour-4 = 青
marker-colour-5 = 紫
marker-colour-6 = ピンク
marker-colour-7 = グレー
panel-capture = キャプチャ
panel-view-capture = キャプチャの設定
panel-view-decoders = デコーダー
panel-view-markers = マーカーと測定
capture-length-seconds = 長さ(秒)
capture-length-samples = サンプル数: { $count }
capture-length-invalid = 長さを秒数で入力してください(例: 2.5)。
capture-length-decimals = 小数点以下は9桁までです。
capture-length-small = このサンプルレートでは1サンプルに満たない長さです。
capture-length-large = キャプチャの上限を超える長さです。
capture-length-no-rate = 先にサンプルレートを設定してください。
# キャプチャのトリガー（トリガーを持つデバイスで表示されます）。
trigger-type = トリガー
trigger-none = トリガーなし
trigger-level-low = レベル：Low
trigger-level-high = レベル：High
trigger-rising = 立ち上がりエッジ
trigger-falling = 立ち下がりエッジ
trigger-any = 任意のエッジ
trigger-pattern = パターン
trigger-fast-pattern = 高速パターン
trigger-channel = トリガーチャンネル（パターンの先頭チャンネル）
trigger-pattern-levels = パターンのレベル（先頭チャンネルから、0 または 1）
capture-pre-trigger = トリガー前のサンプル数
capture-after-trigger = トリガー後のサンプル数：{ $count }
capture-bursts = バースト数（0 なら 1 回のキャプチャ）
# 一緒にキャプチャする基板のチェーン（チェーンできる基板が接続されているときに表示）。
chain-title = 基板のチェーン
chain-help = 配線でつないだ基板は 1 台のデバイスとしてキャプチャします。基板を順に選んでください。最初がマスターです。
chain-name = チェーンの名前
chain-create = チェーンを作成
chain-remove = 削除
chain-shift = ずらし
chain-master = マスター
chain-slave = スレーブ
chain-no-boards = チェーンできる空き基板がありません。
chain-board-missing = （未接続）
capture-channels = 記録するチャンネル
capture-channels-all = すべて
capture-channels-none = なし
capture-no-channel = チャンネルが選ばれていません。開始するには1つ以上選んでください。

### セッションファイル

menu-file-open = 開く…
menu-file-save = 保存
menu-file-save-as = 名前を付けて保存…
menu-file-recent = 最近使ったファイル
menu-file-recent-empty = 最近使ったファイルはありません
menu-file-recent-missing = （見つかりません）
menu-file-recent-remove-missing = 使えない項目を削除
menu-file-recent-clear = リストを消去
dialog-saving = セッションを保存しています…
dialog-opening = セッションを開いています…
dialog-open-title = セッションを開く
dialog-save-title = セッションを保存
dialog-filter-session = ロジックアナライザのセッション
title-untitled = 無題のキャプチャ
notice-view-newer = このファイルの表示設定は新しいバージョンのものなので適用されませんでした。設定はファイル内にそのまま残ります。

### 設定とバージョン情報

menu-file-settings = 設定…
menu-view-scale-up = 表示を拡大
menu-view-next-tab = 次のタブ
menu-view-previous-tab = 前のタブ
menu-view-scale-down = 表示を縮小
menu-view-sample-marks = サンプル点を表示
menu-help-about = バージョン情報
settings-title = 設定
settings-unsaved-title = 未保存のキャプチャ
settings-remember-choice = 選択を記憶する
settings-language = 言語
settings-theme = テーマ
theme-system = システムに合わせる
theme-light = ライト
theme-dark = ダーク
theme-high-contrast = ハイコントラスト
settings-scale = 表示倍率
settings-memory = キャプチャのメモリ上限
settings-memory-unit = MiB
settings-memory-note = 次のキャプチャから有効になります。
settings-memory-invalid = { $min } から { $max } までの整数（MiB）を入力してください。
dialog-close = 閉じる
about-title = バージョン情報
about-body = Logic Analyzer { $version }。デジタル信号を記録してタイムライン上に表示します。シミュレーションデバイスで、ハードウェアなしで試せます。
about-license = GNU General Public License バージョン3のもとで公開されている自由ソフトウェアです。

### Decoders: the sample decoder
decoder-sample-clocked-bits-name = クロック付きビット
decoder-sample-clocked-bits-description = クロック線のエッジでデータ線からビットを読み取り、バイトにまとめます。デコーダーにできることを示すサンプルのデコーダーです。
decoder-sample-clocked-bits-signal-clock = クロック
decoder-sample-clocked-bits-signal-data = データ
decoder-sample-clocked-bits-option-clock_edge = クロックエッジ
decoder-sample-clocked-bits-choice-clock_edge-rising = 立ち上がり
decoder-sample-clocked-bits-choice-clock_edge-falling = 立ち下がり
decoder-sample-clocked-bits-option-bit_order = ビット順
decoder-sample-clocked-bits-choice-bit_order-msb = 最上位ビットが先
decoder-sample-clocked-bits-choice-bit_order-lsb = 最下位ビットが先
decoder-sample-clocked-bits-option-bits = 1 バイトのビット数
decoder-sample-clocked-bits-option-idle = アイドル上限（サンプル数）
ann-sample-clocked-bits-byte = バイト { $value }
ann-sample-clocked-bits-bit = ビット { $value }
ann-sample-clocked-bits-incomplete = 不完全なバイト：{ $value } ビット
ann-sample-clocked-bits-gap = ここでサンプルが失われました

### Decoders: I2C
decoder-i2c-name = I2C
decoder-i2c-description = I2Cバス（クロックとデータの2線）を読み取り、各トランザクションのアドレス、バイト、応答を表示します。
decoder-i2c-signal-scl = クロック (SCL)
decoder-i2c-signal-sda = データ (SDA)
decoder-i2c-option-address = アドレスの表記
decoder-i2c-choice-address-addr7 = 7ビットアドレス（方向ビットなし）
decoder-i2c-choice-address-addr8 = 8ビット値（方向ビットあり）
decoder-i2c-option-radix = 進数
decoder-i2c-choice-radix-hex = 16進数
decoder-i2c-choice-radix-dec = 10進数
decoder-i2c-choice-radix-bin = 2進数
ann-i2c-start = スタート
ann-i2c-repeated-start = リピートスタート
ann-i2c-stop = ストップ
ann-i2c-transaction-write = { $value } への書き込み
ann-i2c-transaction-read = { $value } からの読み出し
ann-i2c-transaction-write-long = { $value } への書き込み: { $second }
ann-i2c-transaction-read-long = { $value } からの読み出し: { $second }
ann-i2c-address-write = アドレス { $value }（書き込み）
ann-i2c-address-read = アドレス { $value }（読み出し）
ann-i2c-data = データ { $value }
ann-i2c-ack = ACK
ann-i2c-nak = NAK
ann-i2c-incomplete = 未完了のトランザクション
ann-i2c-error-byte-cut = { $value } ビット後にバイトが途切れました
ann-i2c-error-address-nak = アドレス { $value } に応答がありません
ann-i2c-error-data-nak = データ { $value } に応答がありません
ann-i2c-error-empty = 空のトランザクション：アドレスがありません
ann-i2c-error-gap = ここでサンプルが失われました

decoder-spi-name = SPI
decoder-spi-description = SPIバス(クロック、イネーブル、1本または2本のデータ線)を読み取ります。各転送のフレームとワード、各データ線の値を表示します。
decoder-spi-signal-mosi = データ出力(MOSI、省略可)
decoder-spi-signal-miso = データ入力(MISO、省略可)
decoder-spi-signal-clk = クロック(SCLK)
decoder-spi-signal-enable = イネーブル(チップセレクト、省略可)
decoder-spi-option-order = ビット順
decoder-spi-option-bits = ワードあたりのビット数(1〜64)
decoder-spi-option-cpol = クロック極性(CPOL)
decoder-spi-option-cpha = クロック位相(CPHA)
decoder-spi-option-enable-active = イネーブル線
decoder-spi-choice-order-msb = 最上位ビットが先
decoder-spi-choice-order-lsb = 最下位ビットが先
decoder-spi-choice-cpol-0 = CPOL = 0:クロックのアイドルはロー
decoder-spi-choice-cpol-1 = CPOL = 1:クロックのアイドルはハイ
decoder-spi-choice-cpha-0 = CPHA = 0:最初のクロックエッジでデータを読む
decoder-spi-choice-cpha-1 = CPHA = 1:2番目のクロックエッジでデータを読む
decoder-spi-choice-enable-active-low = アクティブロー
decoder-spi-choice-enable-active-high = アクティブハイ
ann-spi-word-mosi-full = MOSI: { $value }
ann-spi-word-mosi = { $value }
ann-spi-word-mosi-bare = { $second }
ann-spi-word-miso-full = MISO: { $value }
ann-spi-word-miso = { $value }
ann-spi-word-miso-bare = { $second }
ann-spi-word-incomplete = 不完全なワード:{ $second } ビット({ $value })
ann-spi-error-clock-not-idle-low = フレーム開始時にクロックがロー(アイドルレベル)ではありませんでした
ann-spi-error-clock-not-idle-high = フレーム開始時にクロックがハイ(アイドルレベル)ではありませんでした
ann-spi-error-gap = ここでサンプルが失われました
ann-spi-enable-start = フレーム開始
ann-spi-enable-end = フレーム終了
ann-spi-clock-sample = ビット読み取り

decoder-uart-name = UART
decoder-uart-description = シリアル線(1本、クロックなし)を読み取ります。指定したボーレートで、スタートビット・データ・パリティ・ストップビットのフレームと、そのバイトを表示します。
decoder-uart-signal-line = 線
decoder-uart-option-baud = ボーレート
decoder-uart-option-data-bits = データビット(5〜9)
decoder-uart-option-parity = パリティ
decoder-uart-option-stop-bits = ストップビット
decoder-uart-option-order = ビット順
decoder-uart-option-invert = 信号反転
decoder-uart-option-mode = モード
decoder-uart-choice-parity-none = なし
decoder-uart-choice-parity-even = 偶数
decoder-uart-choice-parity-odd = 奇数
decoder-uart-choice-parity-mark = マーク(常に1)
decoder-uart-choice-parity-space = スペース(常に0)
decoder-uart-choice-stop-1 = ストップビット1
decoder-uart-choice-stop-1-5 = ストップビット1.5
decoder-uart-choice-stop-2 = ストップビット2
decoder-uart-choice-order-lsb = 最下位ビットが先
decoder-uart-choice-order-msb = 最上位ビットが先
decoder-uart-choice-mode-normal = 通常
decoder-uart-choice-mode-address-msb0 = 最上位ビットが0のときアドレス
decoder-uart-choice-mode-address-msb1 = 最上位ビットが1のときアドレス
ann-uart-char-full = { $value } { $third }
ann-uart-char = { $value }
ann-uart-char-bare = { $second }
ann-uart-byte-full = { $value }
ann-uart-byte = { $value }
ann-uart-byte-bare = { $second }
ann-uart-address-full = アドレス { $value }
ann-uart-address = { $value }
ann-uart-address-bare = { $second }
ann-uart-data-full = データ { $value }
ann-uart-data = { $value }
ann-uart-data-bare = { $second }
ann-uart-break = ブレーク
ann-uart-incomplete = 不完全なフレーム
ann-uart-error-parity = パリティエラー
ann-uart-error-framing = フレーミングエラー
ann-uart-error-baud-too-high = ボーレートがキャプチャのサンプルレートに対して高すぎます
ann-uart-error-gap = ここでサンプルが失われました
ann-uart-start = スタート
ann-uart-bit-read = ビット読み取り
decoder-modbus-name = Modbus RTU
decoder-modbus-description = 1つまたは2つのUARTデコーダの結果を読み取ります。マスターの線(要求)とスレーブの線(応答)です。プロトコルの無音区間でバイトをメッセージに分け、CRCを検証し、要求と応答を対応付け、主な機能のデータを読み取ります。
decoder-modbus-input-tx = マスターの線(TXデコーダ)
decoder-modbus-input-rx = スレーブの線(RXデコーダ)
decoder-modbus-option-silence-us = メッセージ間の無音(µs、0 = 自動)
decoder-modbus-option-check = チェック値を検証
decoder-modbus-option-registers = レジスタの表示
decoder-modbus-choice-registers-hex = 16進数
decoder-modbus-choice-registers-dec = 10進数
ann-modbus-req-3-full = { $value }: 保持レジスタの読み出し, { $third } 開始 { $second }
ann-modbus-req-3 = 保持レジスタの読み出し
ann-modbus-req-3-bare = { $value } · F03
ann-modbus-rsp-3-full = { $value }: { $second } レジスタ: { $third }
ann-modbus-rsp-3 = 保持レジスタの読み出し
ann-modbus-rsp-3-bare = { $value } · F03
ann-modbus-req-1-full = { $value }: コイルの読み出し, { $third } 開始 { $second }
ann-modbus-req-1 = コイルの読み出し
ann-modbus-req-1-bare = { $value } · F01
ann-modbus-req-2-full = { $value }: ディスクリート入力の読み出し, { $third } 開始 { $second }
ann-modbus-req-2 = ディスクリート入力の読み出し
ann-modbus-req-2-bare = { $value } · F02
ann-modbus-req-4-full = { $value }: 入力レジスタの読み出し, { $third } 開始 { $second }
ann-modbus-req-4 = 入力レジスタの読み出し
ann-modbus-req-4-bare = { $value } · F04
ann-modbus-req-5-full = { $value }: 単一コイルの書き込み { $second } = { $third }
ann-modbus-req-5 = 単一コイルの書き込み
ann-modbus-req-5-bare = { $value } · F05
ann-modbus-req-6-full = { $value }: 単一レジスタの書き込み { $second } = { $third }
ann-modbus-req-6 = 単一レジスタの書き込み
ann-modbus-req-6-bare = { $value } · F06
ann-modbus-req-15-full = { $value }: 複数コイルの書き込み, { $third } 開始 { $second }
ann-modbus-req-15 = 複数コイルの書き込み
ann-modbus-req-15-bare = { $value } · F15
ann-modbus-req-16-full = { $value }: 複数レジスタの書き込み, { $third } 開始 { $second }
ann-modbus-req-16 = 複数レジスタの書き込み
ann-modbus-req-16-bare = { $value } · F16
ann-modbus-req-22-full = { $value }: レジスタのマスク書き込み { $second }, マスク { $third }
ann-modbus-req-22 = レジスタのマスク書き込み
ann-modbus-req-22-bare = { $value } · F22
ann-modbus-req-23-full = { $value }: 複数レジスタの読み書き: 読み出し { $second }, 書き込み { $third }
ann-modbus-req-23 = 複数レジスタの読み書き
ann-modbus-req-23-bare = { $value } · F23
ann-modbus-req-43-full = { $value }: 機器識別の読み出し, カテゴリ { $second }, オブジェクト開始 { $third }
ann-modbus-req-43 = 機器識別の読み出し
ann-modbus-req-43-bare = { $value } · F43
ann-modbus-rsp-1-full = { $value }: { $second } バイト (コイル): { $third }
ann-modbus-rsp-1 = コイルの読み出し
ann-modbus-rsp-1-bare = { $value } · F01
ann-modbus-rsp-2-full = { $value }: { $second } バイト (入力): { $third }
ann-modbus-rsp-2 = ディスクリート入力の読み出し
ann-modbus-rsp-2-bare = { $value } · F02
ann-modbus-rsp-4-full = { $value }: { $second } レジスタ: { $third }
ann-modbus-rsp-4 = 入力レジスタの読み出し
ann-modbus-rsp-4-bare = { $value } · F04
ann-modbus-rsp-5-full = { $value }: 単一コイルの書き込み { $second }: { $third }
ann-modbus-rsp-5 = 単一コイルの書き込み
ann-modbus-rsp-5-bare = { $value } · F05
ann-modbus-rsp-6-full = { $value }: 単一レジスタの書き込み { $second }: { $third }
ann-modbus-rsp-6 = 単一レジスタの書き込み
ann-modbus-rsp-6-bare = { $value } · F06
ann-modbus-rsp-15-full = { $value }: 複数コイルの書き込み 開始 { $second }: { $third }
ann-modbus-rsp-15 = 複数コイルの書き込み
ann-modbus-rsp-15-bare = { $value } · F15
ann-modbus-rsp-16-full = { $value }: 複数レジスタの書き込み 開始 { $second }: { $third }
ann-modbus-rsp-16 = 複数レジスタの書き込み
ann-modbus-rsp-16-bare = { $value } · F16
ann-modbus-rsp-22-full = { $value }: レジスタのマスク書き込み { $second }: { $third }
ann-modbus-rsp-22 = レジスタのマスク書き込み
ann-modbus-rsp-22-bare = { $value } · F22
ann-modbus-rsp-23-full = { $value }: { $second } レジスタ: { $third }
ann-modbus-rsp-23 = 複数レジスタの読み書き
ann-modbus-rsp-23-bare = { $value } · F23
ann-modbus-rsp-43-full = { $value }: 機器識別の読み出し: { $second } オブジェクト, 適合レベル { $third }
ann-modbus-rsp-43 = 機器識別の読み出し
ann-modbus-rsp-43-bare = { $value } · F43
ann-modbus-fn-other-full = { $value }: 機能 { $second }, { $third } バイト
ann-modbus-fn-other = 機能 { $second }
ann-modbus-fn-other-bare = { $value } · { $second }
ann-modbus-exception-1-full = { $value }: 機能 { $second } 失敗: 不正な機能
ann-modbus-exception-1 = 不正な機能
ann-modbus-exception-1-bare = { $value } · { $third }
ann-modbus-exception-2-full = { $value }: 機能 { $second } 失敗: 不正なデータアドレス
ann-modbus-exception-2 = 不正なデータアドレス
ann-modbus-exception-2-bare = { $value } · { $third }
ann-modbus-exception-3-full = { $value }: 機能 { $second } 失敗: 不正なデータ値
ann-modbus-exception-3 = 不正なデータ値
ann-modbus-exception-3-bare = { $value } · { $third }
ann-modbus-exception-4-full = { $value }: 機能 { $second } 失敗: スレーブ装置の障害
ann-modbus-exception-4 = スレーブ装置の障害
ann-modbus-exception-4-bare = { $value } · { $third }
ann-modbus-exception-5-full = { $value }: 機能 { $second } 失敗: 確認応答
ann-modbus-exception-5 = 確認応答
ann-modbus-exception-5-bare = { $value } · { $third }
ann-modbus-exception-6-full = { $value }: 機能 { $second } 失敗: スレーブ装置ビジー
ann-modbus-exception-6 = スレーブ装置ビジー
ann-modbus-exception-6-bare = { $value } · { $third }
ann-modbus-exception-8-full = { $value }: 機能 { $second } 失敗: メモリパリティエラー
ann-modbus-exception-8 = メモリパリティエラー
ann-modbus-exception-8-bare = { $value } · { $third }
ann-modbus-exception-10-full = { $value }: 機能 { $second } 失敗: ゲートウェイのパス利用不可
ann-modbus-exception-10 = ゲートウェイのパス利用不可
ann-modbus-exception-10-bare = { $value } · { $third }
ann-modbus-exception-11-full = { $value }: 機能 { $second } 失敗: ゲートウェイの対象が無応答
ann-modbus-exception-11 = ゲートウェイの対象が無応答
ann-modbus-exception-11-bare = { $value } · { $third }
ann-modbus-exception-other-full = { $value }: 機能 { $second } 失敗: 例外 { $third }
ann-modbus-exception-other = 例外 { $third }
ann-modbus-exception-other-bare = { $value } · { $third }
ann-modbus-short-full = { $value } バイト: 短すぎます
ann-modbus-short = 短すぎます
ann-modbus-short-bare = { $value }
ann-modbus-long = 256バイトを超えています
ann-modbus-incomplete = 不完全なメッセージ
ann-modbus-error-crc = チェック値 { $value }、期待値 { $second }
ann-modbus-error-line = 線上で破損したバイト
ann-modbus-error-mismatch = 応答が要求に対応しません
ann-modbus-error-no-answer = 応答なし
ann-modbus-error-not-bytes = フレームが8ビットではありません
ann-modbus-error-bad-layout = データが機能に合いません

### Decoders: menu, panel and the selected annotation
menu-decoders = デコーダー
menu-decoders-add = デコーダーを追加
menu-decoders-previous = 前の注釈
menu-decoders-next = 次の注釈
menu-decoders-goto = 選択した注釈へ移動
panel-decoders = デコーダー
decoders-add = デコーダーを追加
decoders-empty = デコーダーはまだありません。追加すると、信号の内容が分かります。
decoders-need-capture = 先に信号をキャプチャするか開いてください。
decoder-state-waiting = 待機中
decoder-state-running = 実行中
decoder-state-finished = 完了
decoder-state-cancelled = キャンセル済み
decoder-state-failed = 失敗
decoder-needs-channels = デコードを開始するチャンネルを選んでください。
decoder-needs-inputs = デコードを開始するには、読み取り元のデコーダを選んでください。
decoder-input-none = — なし —
decoder-channel-none = （なし）
decoder-channel-unavailable = { $name }（記録されていません）
decoder-channel-group-constants = 定数
decoder-channel-group-physical = チャンネル
decoder-channel-group-instance = { $name } · { $prefix }
channel-picker-unassigned = 未割り当て
channel-picker-filter = 入力して絞り込み
channel-picker-pick = 信号ビューでレーンを選ぶ（Escape で取り消し）
decoder-bus-remove-line = 最後のラインを外す
decoder-bus-fill-following = 続くチャンネルで埋める
decoder-bus-fill-names = 名前で埋める
channel-picker-no-match = 一致するチャンネルはありません
channel-picker-used-by = { $name } が使用中
channel-picker-recognised = 名前で検出
decoder-channels-unrecorded = このデコーダーのチャンネルが記録されていないため、デコーダーは実行されません。
decoder-annotations = 注釈数: { $number }
decoder-incomplete = 結果は不完全です

### Decoders: the simulation of signals that are valid for a decoder
decoder-generator-errors = シミュレートした信号にわざとエラーを入れる
decoder-generator-rate = おおよそこの数に 1 バイトが途中で切れます

### Decoders: running, cancelling and the memory limit
decoder-cancel = キャンセル
# The button in the header of a decoder that opens the list of the channels it publishes.
settings-decoder-memory = デコーダーの結果のメモリ上限
settings-decoder-memory-note = すべてのデコーダーで共有します。次の実行から有効です。

### Decoders: stacking
decoder-source = 入力元
decoder-source-capture = キャプチャ
dialog-remove-decoder-title = デコーダーを削除
dialog-remove-decoder-body = このデコーダーから他のデコーダーが読み取っています。削除するとそれらも削除されます。キャプチャには影響しません。
dialog-remove-decoder-confirm = すべて削除

### Decoders: saving and opening
notice-decoders-newer = このファイルには、より新しいバージョンのアプリケーションのデコーダーが含まれています。そのまま保持され表示されませんが、キャプチャは通常どおり開きます。
notice-layout-newer = このファイルには、新しいバージョンのアプリケーションが保存した信号の高さが含まれています。そのまま保持され表示されません。取り込みは自動の高さで開きます。
notice-virtual-lanes-newer = このファイルで表示していた仮想チャンネルは新しいバージョンで保存されたため、表示しません。ファイルにはそのまま残ります。
notice-virtual-lanes-dropped = このファイルにないデコーダーまたはチャンネルの仮想チャンネル: { $text } 個。表示しません。
notice-buses-newer = このファイルのバスは新しいバージョンで保存されたため、表示しません。ファイルにはそのまま残ります。
notice-buses-changed = 保存時のとおりに復元できなかったバス: { $text }。存在しないラインは外し、チャンネル名がバスの規則に合わなくなったバスやラインが2本未満になったバスはグループを解除しました。
notice-buses-decoder-removed = 削除したデコーダーのチャンネルを次のバスから外しました: { $text }。ラインが2本未満になったバスはグループを解除しました。
notice-source-removed = { $text } が削除されました。そのチャンネルを読み取っていたデコーダーの役割は空になりました。別のチャンネルを選んでください。
notice-outputs-removed = 他のデコーダーが読んでいた式がなくなったため、そのチャネルが外れました: { $text }。別のチャネルを選んでください。
notice-channel-names-cleared = このファイルの一部のチャンネル名は使えなくなったため（重複した名前、またはドットを含む名前）、次のチャンネルは既定のラベルで表示されます：{ $text }。必要に応じて名前を付け直してください。
notice-results-outdated = 次のデコーダーの保存済み結果は以前のバージョンで作成されたため、再度デコードしています：{ $text }。
settings-save-decoder-results = デコード結果をセッションと一緒に保存する
settings-save-decoder-results-note = ファイルが大きくなります。保存しない場合は、ファイルを開くときにデコーダーが再実行されます。

### Tabs
tabs-capture = キャプチャ
tabs-unsaved-capture = { $rate }、{ $length }
tabs-untitled = 無題 { $number }
tabs-keep = このキャプチャを専用のタブに残す
tabs-close = 閉じる
tabs-clear = クリア
tabs-copy = コピー先
tabs-copy-decoders = デコーダー
tabs-copy-channels = チャンネル設定
tabs-copy-all = すべての設定
tabs-locked = キャプチャまたはファイル操作の実行中はタブを切り替えられません
notice-tab-restore-failed = 前回のタブを復元できなかったため、空の状態で表示しています: { $text }
dialog-close-tab-title = タブを閉じますか?
dialog-close-tab-body = タブ「{ $text }」は保存されていません。どうしますか?
dialog-close-failed-title = タブを保持できませんでした
dialog-close-failed-body = 次の起動用に保持できなかったタブがあります: { $text }。ファイルに保存するか、失ってもかまわずに閉じるか、戻ってください。
dialog-close-anyway = このまま閉じる
dialog-overwrite-open-title = 開いているファイルを置き換えますか?
dialog-overwrite-open-body = ファイル「{ $text }」は別のタブで開いています。ここに保存すると置き換えられます。そのタブには引き続き元のデータが表示されます。
dialog-overwrite-open-confirm = 置き換える

notice-unknown-option = 次のコマンドラインオプションは不明のため無視されました: { $text }。コマンドラインで指定したファイルは開かれます。
status-files-waiting = 待機中のファイル: { FORMAT_NUMBER($count) } 件
instance-unreachable-title = Logic Analyzer は既に実行中です
instance-unreachable-body = Logic Analyzer は既に実行中ですが応答がないため、ファイルを開けませんでした。そのウィンドウに切り替えるか、終了して (またはタスク マネージャーで終了して) からもう一度お試しください。
decoder-pcf8574-name = I2C ポートエキスパンダ
decoder-pcf8574-description = I2C デコーダの結果を読み、PCF8574 または PCF8574A の 8 本のピン P0〜P7 を追います。チップに書き込まれた各バイトがピンを設定し、読み出された各バイトがピンを示します。ピンは他のデコーダが読める仮想チャネルです。
decoder-pcf8574-chip = チップ
decoder-pcf8574-chip-pcf8574 = PCF8574 (0x20–0x27)
decoder-pcf8574-chip-pcf8574a = PCF8574A (0x38–0x3F)
decoder-pcf8574-address = アドレスピン A2 A1 A0
decoder-parallel-name = パラレルバス
decoder-parallel-description = パラレルバス（データ線とアドレス線、リード／ライトストローブ、チップセレクト、制御線）を読みます。ストローブのサンプリングエッジごとに 1 サイクルを、方向・アドレス・データとともに示します。プリセットは既知のバスのレベルとエッジを設定し、線を名前で見つけます。
decoder-logic-name = 論理式
decoder-logic-description = VHDL のサブセットの式（and、or、xor、not、スライス、比較、when … else）で、チャンネルからチャンネルを計算します。各出力はレーンとして表示でき、他のデコーダーで読めるチャンネルです。入力は名前で見つけます。
decoder-logic-option-formulas = 式
logic-apply = 適用
logic-inputs = 入力
logic-not-applied = 変更は適用されていません
logic-input-name = 新しい入力の名前
logic-input-add = 入力を追加
logic-input-name-invalid = 数式で使える名前ではありません。ラテン文字で始め、続けて文字・数字・単独の下線を使い、16 文字以内で、予約語以外にしてください。
logic-input-name-taken = ほかの入力または出力がこの名前を使っています。
logic-input-rename = 名前を変更…
logic-input-remove = 入力を削除
logic-input-to-choose = 未選択：すべてのラインにチャンネルが割り当てられるまで何も計算されません。
logic-error-syntax = { $expected ->
    [value] 値
    [name] 名前
    [number] 数
    [bit] '0' か '1'
    [assign] 「<=」
    [semicolon] 「;」
    [close] 「)」
    [else] 「else」
    [downto] 「downto」
    [quote] 「"」
   *[formula] 式
} が必要ですが、{ $at ->
    [end] テキストの終わり
    [line-end] 行の終わり
   *[token] 「{ $found }」
} があります。
logic-error-mixed = 「{ $first }」と「{ $second }」には、どちらが先かを示す括弧が必要です。
logic-error-chain = 「{ $operator }」は連ねて書けません。括弧を付けてください。
logic-error-reserved = 「{ $name }」は予約語なので名前にできません。
logic-error-name = 「{ $name }」は正しい名前ではありません。ラテン文字で始め、文字・数字・単独の下線で 16 文字までにしてください。
logic-error-bits = { $text } は正しいビット列ではありません。0 と 1 で 1～32 ビット、または x の後に 16 進数字です。
logic-error-downto = 添字は「downto」で大きい方から小さい方へ書いてください。
logic-error-index = { $name }({ $index }) は入力の範囲外です。この入力の線は { $width } 本です。
logic-error-width = 両辺のビット数が { $left } と { $right } です。同じ幅の値を比べてください。
logic-error-not-bit = 「{ $name }」には複数の線があります。添字で 1 本を選ぶか、ビット列と比べてください。
logic-error-twice = 「{ $name }」が 2 回代入されています。
logic-error-order = 「{ $name }」がその式より前で使われています。その式を上へ移してください。
logic-error-input-output = 「{ $name }」は入力の名前なので出力にできません。
logic-error-too-many = 上限 { $limit } を超えています。出力は 32 個、1 つの入力の線は 32 本、入力の線は合計 96 本までです。
logic-error-too-deep = 入れ子が { $limit } 段を超えています。式を分けてください。
logic-error-too-long = テキストが { $limit } バイトを超えています。
logic-error-more = 表示されていない問題: { $count }。
decoder-parallel-bus-d = データ(D)
decoder-parallel-bus-a = アドレス(A、省略可)
decoder-parallel-signal-rd = リードストローブ(RD、省略可)
decoder-parallel-signal-wr = ライトストローブ(WR、省略可)
decoder-parallel-signal-iord = I/O リードストローブ(IORD、省略可)
decoder-parallel-signal-iowr = I/O ライトストローブ(IOWR、省略可)
decoder-parallel-signal-e = イネーブルストローブ(E、省略可)
decoder-parallel-signal-psen = プログラムストアイネーブル(PSEN、省略可)
decoder-parallel-signal-ale = アドレスラッチイネーブル(ALE、省略可)
decoder-parallel-signal-rw = リード／ライト(R/W、省略可)
decoder-parallel-signal-cs = チップセレクト(CS、省略可)
decoder-parallel-signal-io-m = I/O またはメモリ(IO/M、省略可)
decoder-parallel-signal-rs = レジスタセレクト(RS、省略可)
decoder-parallel-signal-ready = レディ(READY、省略可)
decoder-parallel-option-preset = プリセット
decoder-parallel-preset-none = なし
decoder-parallel-preset-memory = メモリ (RD、WR、CS はローアクティブ)
decoder-parallel-preset-i8080 = Intel 8080 (IO/M)
decoder-parallel-preset-m6800 = Motorola 6800 (E、R/W)
decoder-parallel-preset-i8051 = Intel 8051 (ALE、PSEN、AD)
decoder-parallel-preset-multibus = Multibus (XACK)
decoder-parallel-preset-hd44780 = HD44780 ディスプレイ（直接接続）
decoder-parallel-preset-hd44780-backpack = HD44780 ディスプレイ（PCF8574 モジュール経由）
decoder-parallel-option-rd-level = RD のアクティブレベル
decoder-parallel-option-wr-level = WR のアクティブレベル
decoder-parallel-option-iord-level = IORD のアクティブレベル
decoder-parallel-option-iowr-level = IOWR のアクティブレベル
decoder-parallel-option-psen-level = PSEN のアクティブレベル
decoder-parallel-option-e-level = E のアクティブレベル
decoder-parallel-option-ale-level = ALE のアクティブレベル
decoder-parallel-option-cs-level = CS のアクティブレベル
decoder-parallel-option-rd-edge = RD のサンプリングエッジ
decoder-parallel-option-wr-edge = WR のサンプリングエッジ
decoder-parallel-option-iord-edge = IORD のサンプリングエッジ
decoder-parallel-option-iowr-edge = IOWR のサンプリングエッジ
decoder-parallel-option-psen-edge = PSEN のサンプリングエッジ
decoder-parallel-option-e-edge = E のサンプリングエッジ
decoder-parallel-option-rw-read = リード時の R/W レベル
decoder-parallel-option-io-m-io = I/O 時の IO/M レベル
decoder-parallel-option-settle = ストローブなしの安定時間（サンプル）
decoder-parallel-choice-low = ロー
decoder-parallel-choice-high = ハイ
decoder-parallel-choice-end = パルスの終わり
decoder-parallel-choice-start = パルスの始まり
ann-parallel-write-max = W { $value }
ann-parallel-write-full = W { $second }
ann-parallel-write = W { $third }
ann-parallel-write-bare = W
ann-parallel-read-max = R { $value }
ann-parallel-read-full = R { $second }
ann-parallel-read = R { $third }
ann-parallel-read-bare = R
ann-parallel-cycle-max = { $value }
ann-parallel-cycle-full = { $second }
ann-parallel-cycle = { $third }
ann-parallel-cycle-bare = ?
ann-parallel-unstable = 不安定: { $value }
ann-parallel-overlap = リードとライトのストローブが同時
ann-pcf8574-write-full = 0x{ $value } · { $second }
ann-pcf8574-write = 0x{ $value }
ann-pcf8574-write-bare = { $value }
ann-pcf8574-read-long = 読み出し 0x{ $value } · { $second }
ann-pcf8574-read = R { $value }
ann-pcf8574-nak-long = 応答なし
ann-pcf8574-nak = NAK
# レーンのコンテキストメニューとバスの見出し（仕様 028）。
lane-menu-make-bus = バスを作成
lane-menu-show-value = 値として表示
lane-menu-show-lines = ラインとして表示
lane-menu-fold = 折りたたむ
lane-menu-unfold = 展開する
lane-menu-rename-bus = 名前を変更
lane-menu-ungroup = グループを解除
bus-missing = { $count ->
   *[other] 欠けているライン：{ $text }
}
# バスの名前の規則による拒否（チャンネル名付き、仕様 028）。
refused-bus-repeat = チャンネル { $text } はバスの別のラインと同じ番号です。番号の異なるラインを選んでください。何も変更されていません。
refused-bus-other-prefix = チャンネル { $text } の名前はほかのラインと同じ接頭辞で始まっていません。D0 から D7 のように接頭辞が共通のラインを選んでください。何も変更されていません。
refused-bus-no-number = チャンネル { $text } の名前は数字で終わっていません。D0 から D7 のように番号付きの名前のラインを選ぶか、チャンネル名を変更してください。何も変更されていません。
refused-bus-in-bus = チャンネル { $text } はすでにバスのラインです。ほかのラインを選ぶか、先にそのバスを解除してください。何も変更されていません。
refused-bus-too-wide = チャンネル { $text } までのラインは 32 を超える番号にわたります。32 以内の番号にわたるラインを選んでください。何も変更されていません。
refused-bus-too-few = バスには 2 本以上のラインが必要ですが、チャンネル { $text } の隣に同じ接頭辞のラインがありません。まとめるラインを選択するか、チャンネル名を変更してください。何も変更されていません。
channel-picker-group-buses = バス
channel-picker-bus-lines = { $count ->
   *[other] { FORMAT_NUMBER($count) } 本のライン
}
notice-bus-lines-left-out = バスのラインがデコーダーの読める数より多いため、次のラインは使われません: { $text }。
