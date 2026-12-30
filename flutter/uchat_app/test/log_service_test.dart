import 'package:flutter_test/flutter_test.dart';
import 'package:uchat_app/services/log_service.dart';

void main() {
  test('log service degrades safely before native client initialization', () {
    final log = LogService();
    expect(log.logPath(), isNull);
    expect(log.logTail(maxLines: 20, maxBytes: 1024), isNull);
    log.info('uchat.test', 'safe fallback');
    log.warn('uchat.test', 'safe fallback');
    log.error('uchat.test', 'safe fallback');
  });
}
