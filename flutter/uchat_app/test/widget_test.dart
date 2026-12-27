import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'package:flutter/widgets.dart';

import 'package:uchat_app/l10n/app_strings.dart';
import 'package:uchat_app/main.dart';

void main() {
  testWidgets('App smoke test', (WidgetTester tester) async {
    await tester.pumpWidget(const ProviderScope(child: UchatApp()));
    expect(find.text('Uchat'), findsOneWidget);
  });

  test('English localization lookup', () {
    const loc = AppLocalizations(Locale('en'));
    expect(loc.tr('会话'), 'Chats');
    expect(loc.tr('未知文案'), '未知文案');
    const zh = AppLocalizations(Locale('zh'));
    expect(zh.tr('会话'), '会话');
  });
}
