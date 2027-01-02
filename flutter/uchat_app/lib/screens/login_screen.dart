import 'dart:async';

import 'package:flutter/services.dart';

import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import 'main_shell.dart';
import 'server_settings_sheet.dart';

class LoginScreen extends ConsumerStatefulWidget {
  const LoginScreen({super.key});

  @override
  ConsumerState<LoginScreen> createState() => _LoginScreenState();
}

class _LoginScreenState extends ConsumerState<LoginScreen> {
  final _useridController = TextEditingController();
  final _passwordController = TextEditingController();
  bool _loading = false;
  bool _initialized = false;
  bool _isLoginMode = true;
  String? _initError;

  @override
  void initState() {
    super.initState();
    _initClient();
  }

  Future<void> _initClient() async {
    try {
      final url = await ref.read(settingsServiceProvider).getServerUrl();
      await ref.read(chatRepositoryProvider).initClient(url);
      ref.read(logServiceProvider).info('uchat.ui.login', '客户端初始化完成');
      if (!mounted) return;
      setState(() {
        _initialized = true;
        _initError = null;
      });
      final state = await ref.read(chatRepositoryProvider).getStateSnapshot();
      if (state.loggedIn && mounted) {
        unawaited(ref.read(pushServiceProvider).onLoggedIn());
        if (!mounted) return;
        Navigator.of(
          context,
        ).pushReplacement(MaterialPageRoute(builder: (_) => const MainShell()));
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _initialized = true;
          _initError = e.toString();
        });
        AppToast.error(context, context.tr('初始化客户端失败'), detail: e.toString());
      }
    }
  }

  Future<void> _openSettings() async {
    await showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      builder: (_) => const ServerSettingsSheet(),
    );
    await _initClient();
  }

  String _summarizeError(Object e) {
    var text = e.toString();
    final wrapped = RegExp(
      r'AnyhowException\((.*)\)',
      dotAll: true,
    ).firstMatch(text);
    if (wrapped != null) {
      text = wrapped.group(1)!.trim();
      if (text.startsWith('"') && text.endsWith('"') && text.length > 1) {
        text = text.substring(1, text.length - 1);
      }
    }
    text = text.replaceFirst(RegExp(r'^AnyhowException:\s*'), '');
    final firstLine = text.split('\n').first;
    if (firstLine.contains('error sending request') ||
        firstLine.contains('Connection refused') ||
        firstLine.contains('dns error') ||
        firstLine.contains('tcp connect')) {
      return context.tr('无法连接服务器，请检查服务器地址与网络');
    }
    if (firstLine.length <= 80) return firstLine;
    return '${firstLine.substring(0, 80)}…';
  }

  Future<void> _login() async {
    if (_initError != null) {
      AppToast.error(context, context.tr('客户端与服务器版本不兼容'));
      return;
    }
    if (!_initialized) {
      AppToast.info(context, context.tr('客户端尚未就绪，请稍候或检查服务器设置'));
      return;
    }
    setState(() => _loading = true);

    try {
      final userid = int.parse(_useridController.text);
      await ref
          .read(chatRepositoryProvider)
          .login(userid, _passwordController.text);
      await ref.read(chatRepositoryProvider).connectWs();
      unawaited(ref.read(pushServiceProvider).onLoggedIn());

      if (mounted) {
        Navigator.of(
          context,
        ).pushReplacement(MaterialPageRoute(builder: (_) => const MainShell()));
      }
    } on FormatException {
      if (mounted) {
        AppToast.error(context, context.tr('请输入有效的用户 ID'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, _summarizeError(e), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _register() async {
    if (_initError != null) {
      AppToast.error(context, context.tr('客户端与服务器版本不兼容'));
      return;
    }
    if (!_initialized) {
      AppToast.info(context, context.tr('客户端尚未就绪，请稍候或检查服务器设置'));
      return;
    }
    setState(() => _loading = true);

    try {
      final userId = await ref
          .read(chatRepositoryProvider)
          .register(_useridController.text, _passwordController.text);
      if (mounted) {
        AppToast.success(
          context,
          '注册成功，用户 ID: $userId',
          detail: context.tr('请使用该用户 ID 登录。'),
        );
        setState(() {
          _isLoginMode = true;
          _useridController.text = '$userId';
        });
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, _summarizeError(e), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Stack(
        children: [
          SafeArea(
            child: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 400),
                child: SingleChildScrollView(
                  padding: const EdgeInsets.all(24),
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Icon(
                        Icons.chat_bubble_outline,
                        size: 88,
                        color: Theme.of(context).colorScheme.primary,
                      ),
                      const SizedBox(height: 12),
                      Text(
                        'Uchat',
                        style: Theme.of(context).textTheme.headlineMedium,
                      ),
                      const SizedBox(height: 32),
                      if (_initError != null) ...[
                        Container(
                          width: double.infinity,
                          padding: const EdgeInsets.all(12),
                          decoration: BoxDecoration(
                            color: Theme.of(context).colorScheme.errorContainer,
                            borderRadius: BorderRadius.circular(12),
                          ),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                context.tr(
                                  (_initError ?? '').contains('不兼容') ||
                                          (_initError ?? '').contains('最低支持版本')
                                      ? '客户端与服务器版本不兼容'
                                      : '初始化客户端失败',
                                ),
                                style: TextStyle(
                                  fontWeight: FontWeight.bold,
                                  color: Theme.of(
                                    context,
                                  ).colorScheme.onErrorContainer,
                                ),
                              ),
                              const SizedBox(height: 6),
                              SelectableText(
                                _initError!,
                                style: TextStyle(
                                  color: Theme.of(
                                    context,
                                  ).colorScheme.onErrorContainer,
                                ),
                              ),
                              const SizedBox(height: 6),
                              Row(
                                children: [
                                  TextButton(
                                    onPressed: () async {
                                      await Clipboard.setData(
                                        ClipboardData(text: _initError!),
                                      );
                                      if (context.mounted) {
                                        AppToast.success(
                                          context,
                                          context.tr('已复制到剪贴板'),
                                        );
                                      }
                                    },
                                    child: Text(context.tr('复制')),
                                  ),
                                  TextButton(
                                    onPressed: _initClient,
                                    child: Text(context.tr('重试')),
                                  ),
                                ],
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(height: 16),
                      ],
                      TextField(
                        controller: _useridController,
                        decoration: InputDecoration(
                          labelText: _isLoginMode
                              ? context.tr('用户 ID')
                              : context.tr('用户名'),
                          border: const OutlineInputBorder(),
                          prefixIcon: const Icon(Icons.person),
                        ),
                        keyboardType: _isLoginMode
                            ? TextInputType.number
                            : TextInputType.text,
                      ),
                      const SizedBox(height: 16),
                      TextField(
                        controller: _passwordController,
                        decoration: InputDecoration(
                          labelText: context.tr('密码'),
                          border: OutlineInputBorder(),
                          prefixIcon: Icon(Icons.lock),
                        ),
                        obscureText: true,
                        onSubmitted: (_) =>
                            _isLoginMode ? _login() : _register(),
                      ),
                      const SizedBox(height: 24),
                      SizedBox(
                        width: double.infinity,
                        child: FilledButton(
                          onPressed: _loading || !_initialized
                              ? null
                              : (_isLoginMode ? _login : _register),
                          child: _loading
                              ? const SizedBox(
                                  width: 20,
                                  height: 20,
                                  child: CircularProgressIndicator(
                                    strokeWidth: 2,
                                  ),
                                )
                              : Text(
                                  _isLoginMode
                                      ? context.tr('登录')
                                      : context.tr('注册'),
                                ),
                        ),
                      ),
                      const SizedBox(height: 12),
                      TextButton(
                        onPressed: _loading
                            ? null
                            : () =>
                                  setState(() => _isLoginMode = !_isLoginMode),
                        child: Text(
                          _isLoginMode
                              ? context.tr('没有账号？注册')
                              : context.tr('已有账号？登录'),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          Positioned(
            right: 16,
            bottom: 16,
            child: SafeArea(
              child: FloatingActionButton(
                onPressed: _openSettings,
                tooltip: context.tr('服务器设置'),
                child: const Icon(Icons.settings),
              ),
            ),
          ),
        ],
      ),
    );
  }

  @override
  void dispose() {
    _useridController.dispose();
    _passwordController.dispose();
    super.dispose();
  }
}
