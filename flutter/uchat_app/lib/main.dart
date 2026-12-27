import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'l10n/app_strings.dart';
import 'providers/app_providers.dart';
import 'screens/login_screen.dart';
import 'services/settings_service.dart';
import 'src/rust/api/frb_generated.dart';
import 'theme/app_theme.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  final localeCode = await SettingsService().getLocaleCode();
  runApp(
    ProviderScope(
      overrides: [
        appLocaleProvider.overrideWith(
          (ref) => Locale(localeCode == 'en' ? 'en' : 'zh'),
        ),
      ],
      child: const UchatApp(),
    ),
  );
}

class UchatApp extends ConsumerWidget {
  const UchatApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final locale = ref.watch(appLocaleProvider);
    return MaterialApp(
      title: 'Uchat',
      locale: locale,
      supportedLocales: const [Locale('zh'), Locale('en')],
      localizationsDelegates: const [
        AppLocalizations.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      theme: AppTheme.light(),
      darkTheme: AppTheme.dark(),
      home: const LoginScreen(),
    );
  }
}
