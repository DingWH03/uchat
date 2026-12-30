import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'l10n/app_strings.dart';
import 'providers/app_providers.dart';
import 'screens/login_screen.dart';
import 'services/log_service.dart';
import 'services/settings_service.dart';
import 'src/rust/api/frb_generated.dart';
import 'theme/app_theme.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  final logService = LogService();
  FlutterError.onError = (details) {
    logService.error('uchat.ui.flutter', details.exceptionAsString());
    FlutterError.presentError(details);
  };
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
      localizationsDelegates: [
        AppLocalizations.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      theme: AppTheme.light(),
      darkTheme: AppTheme.dark(),
      home: const LoginScreen(),
    );
  }
}
