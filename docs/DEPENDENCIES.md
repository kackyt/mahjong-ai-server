# 依存関係グラフ

プロジェクト内のクレート間の依存関係を以下に示します。

```mermaid
graph TD
    subgraph Core
        mahjong_core["mahjong_core"]
    end

    subgraph Libraries
        game_lib["game_lib"] --> mahjong_core
        ai_dll["ai_dll"] --> proc_macros["proc_macros"]
    end

    subgraph Bridges
        ai_bridge["ai_bridge"] --> mahjong_core
    end

    subgraph Applications
        server["server"] --> ai_bridge
        server --> mahjong_core
        
        sample["sample"] --> mahjong_core
        
        app["app"] --> ai_bridge
        app --> mahjong_core
    end
```

## クレート概要

- **mahjong_core**: 麻雀のコアロジック（牌、役判定、点数計算など）を提供します。
- **game_lib**: `mahjong_core` を使用したゲーム進行ライブラリ（詳細要確認）。
- **ai_bridge**: まうじゃんプラグイン形式のインターフェースを提供するブリッジライブラリ。
- **server**: 麻雀AIサーバーのメインプログラム。
- **app**: GUIアプリケーション（Iced使用）。
- **sample**: サンプルアプリケーション。
