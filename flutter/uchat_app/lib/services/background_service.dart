import 'package:flutter/services.dart';

/// Android 后台前台服务桥接；其他平台调用时静默忽略。
class BackgroundService {
  static const _channel = MethodChannel('com.uchat.uchat_app/platform');

  static Future<void> start() async {
    try {
      await _channel.invokeMethod<void>('startBackgroundService');
    } catch (_) {}
  }

  static Future<void> stop() async {
    try {
      await _channel.invokeMethod<void>('stopBackgroundService');
    } catch (_) {}
  }
}
