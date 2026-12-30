import 'package:flutter/foundation.dart';

import '../src/rust/api/api.dart' as rust_api;

/// Flutter 侧日志与诊断入口：通过 FRB 转发到共享的 Rust `uchat_logging`。
class LogService {
  void debug(String target, String message) => _log('debug', target, message);

  void info(String target, String message) => _log('info', target, message);

  void warn(String target, String message) => _log('warn', target, message);

  void error(String target, String message) => _log('error', target, message);

  void _log(String level, String target, String message) {
    try {
      rust_api.logMessage(level: level, target: target, message: message);
    } catch (e) {
      if (kDebugMode) {
        debugPrint('[$level] $target: $message ($e)');
      }
    }
  }

  /// 客户端持久化日志文件路径；客户端尚未初始化时返回 null。
  String? logPath() {
    try {
      return rust_api.diagnosticsLogPath();
    } catch (_) {
      return null;
    }
  }

  /// 读取已脱敏的日志尾部，供设置页诊断展示。
  String? logTail({int maxLines = 300, int maxBytes = 48 * 1024}) {
    try {
      return rust_api.diagnosticsLogTail(
        maxLines: maxLines,
        maxBytes: maxBytes,
      );
    } catch (_) {
      return null;
    }
  }
}
