import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:jpush_flutter/jpush_flutter.dart';
import 'package:jpush_flutter/jpush_interface.dart';

typedef RegisterPushToken =
    Future<void> Function(String token, String platform, String provider);
typedef UnregisterPushToken = Future<void> Function(String token);

/// 推送 SDK 抽象，便于在没有原生插件的平台/单元测试中替换。
abstract class PushSdk {
  bool get isSupported;
  String get platform;

  Future<void> setup({
    required String appKey,
    required bool production,
    required String channel,
    required bool debug,
  });

  void requestNotificationPermission();
  void addOnConnected(Future<void> Function() onConnected);
  Future<String> getRegistrationId();
}

/// 极光推送 SDK 适配：一个 SDK 聚合华为/小米/OPPO/vivo/荣耀等中国厂商通道与 iOS APNs。
class JpushSdk implements PushSdk {
  JPushFlutterInterface? _client;

  JPushFlutterInterface get _jpush => _client ??= JPush.newJPush();

  @override
  bool get isSupported =>
      Platform.isAndroid ||
      Platform.isIOS ||
      Platform.operatingSystem == 'ohos';

  @override
  String get platform {
    if (Platform.isIOS) return 'ios';
    if (Platform.isAndroid) return 'android';
    return 'harmony';
  }

  @override
  Future<void> setup({
    required String appKey,
    required bool production,
    required String channel,
    required bool debug,
  }) async {
    _jpush.setup(
      appKey: appKey,
      production: production,
      channel: channel,
      debug: debug,
    );
  }

  @override
  void requestNotificationPermission() {
    if (Platform.isIOS) {
      _jpush.applyPushAuthority();
    } else if (Platform.isAndroid) {
      _jpush.requestRequiredPermission();
    }
  }

  @override
  void addOnConnected(Future<void> Function() onConnected) {
    _jpush.addEventHandler(
      onConnected: (_) async {
        await onConnected();
        return null;
      },
    );
  }

  @override
  Future<String> getRegistrationId() => _jpush.getRegistrationID();
}

/// 管理 JPush registration_id 的获取、登录后注册、刷新与退出注销。
class PushService {
  PushService({
    PushSdk? sdk,
    required RegisterPushToken registerToken,
    required UnregisterPushToken unregisterToken,
    String? appKey,
    String? channel,
    bool? production,
    this.provider = 'jpush',
  }) : _sdk = sdk ?? JpushSdk(),
       _registerToken = registerToken,
       _unregisterToken = unregisterToken,
       appKey = appKey ?? const String.fromEnvironment('JPUSH_APP_KEY'),
       channel =
           channel ??
           const String.fromEnvironment(
             'JPUSH_CHANNEL',
             defaultValue: 'developer-default',
           ),
       production =
           production ?? const bool.fromEnvironment('JPUSH_PRODUCTION');

  final PushSdk _sdk;
  final RegisterPushToken _registerToken;
  final UnregisterPushToken _unregisterToken;
  final String appKey;
  final String channel;
  final bool production;
  final String provider;

  Future<void>? _initializing;
  Future<void>? _syncing;
  bool _initialized = false;
  String? _lastRegisteredToken;

  bool get isConfigured => _sdk.isSupported && appKey.trim().isNotEmpty;

  Future<void> onLoggedIn() async {
    if (!isConfigured) return;
    try {
      await _ensureInitialized();
      await syncToken();
    } catch (e) {
      debugPrint('push initialization failed: $e');
    }
  }

  Future<void> _ensureInitialized() async {
    if (_initialized) return;
    final pending = _initializing;
    if (pending != null) {
      await pending;
      return;
    }
    final future = _setup();
    _initializing = future;
    try {
      await future;
    } catch (_) {
      _initializing = null;
      rethrow;
    }
  }

  Future<void> _setup() async {
    _sdk.addOnConnected(syncToken);
    await _sdk.setup(
      appKey: appKey.trim(),
      production: production,
      channel: channel,
      debug: kDebugMode,
    );
    _sdk.requestNotificationPermission();
    _initialized = true;
  }

  Future<void> syncToken() async {
    if (!isConfigured || !_initialized) return;
    final pending = _syncing;
    if (pending != null) {
      await pending;
      return;
    }
    final future = _syncTokenOnce();
    _syncing = future;
    try {
      await future;
    } finally {
      _syncing = null;
    }
  }

  Future<void> _syncTokenOnce() async {
    try {
      var token = '';
      for (var attempt = 0; attempt < 6 && token.isEmpty; attempt++) {
        token = (await _sdk.getRegistrationId()).trim();
        if (token.isEmpty) {
          await Future<void>.delayed(
            Duration(milliseconds: 500 * (attempt + 1)),
          );
        }
      }
      if (token.isEmpty || token == _lastRegisteredToken) return;
      await _registerToken(token, _sdk.platform, provider);
      _lastRegisteredToken = token;
    } catch (e) {
      debugPrint('push token sync failed: $e');
    }
  }

  Future<void> onLoggedOut() async {
    var token = _lastRegisteredToken;
    if (token == null && isConfigured) {
      try {
        final rid = (await _sdk.getRegistrationId()).trim();
        if (rid.isNotEmpty) token = rid;
      } catch (e) {
        debugPrint('read push token before logout failed: $e');
      }
    }
    if (token != null && token.isNotEmpty) {
      try {
        await _unregisterToken(token);
      } catch (e) {
        debugPrint('unregister push token failed: $e');
      }
    }
    _lastRegisteredToken = null;
  }
}
