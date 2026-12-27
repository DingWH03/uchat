import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';

enum AppToastType { info, success, error }

/// 悬浮提示：默认数秒后消失；点击可展开详情，展开后不再自动关闭。
class AppToast {
  AppToast._();

  static OverlayEntry? _entry;

  /// [message] 折叠时显示的一行摘要；[detail] 展开后的完整内容（缺省用 message）。
  static void show(
    BuildContext context, {
    required String message,
    String? detail,
    AppToastType type = AppToastType.info,
    Duration duration = const Duration(seconds: 3),
  }) {
    dismiss();

    final overlay = Overlay.maybeOf(context, rootOverlay: true);
    if (overlay == null) return;

    late OverlayEntry entry;
    entry = OverlayEntry(
      builder: (context) => _ToastCard(
        message: message,
        detail: detail ?? message,
        type: type,
        duration: duration,
        onDismiss: () {
          if (_entry == entry) {
            _entry?.remove();
            _entry = null;
          }
        },
      ),
    );
    _entry = entry;
    overlay.insert(entry);
  }

  static void info(BuildContext context, String message, {String? detail}) =>
      show(context, message: message, detail: detail, type: AppToastType.info);

  static void success(BuildContext context, String message, {String? detail}) =>
      show(context, message: message, detail: detail, type: AppToastType.success);

  static void error(BuildContext context, String message, {String? detail}) =>
      show(context, message: message, detail: detail, type: AppToastType.error);

  static void dismiss() {
    _entry?.remove();
    _entry = null;
  }
}

class _ToastCard extends StatefulWidget {
  final String message;
  final String detail;
  final AppToastType type;
  final Duration duration;
  final VoidCallback onDismiss;

  const _ToastCard({
    required this.message,
    required this.detail,
    required this.type,
    required this.duration,
    required this.onDismiss,
  });

  @override
  State<_ToastCard> createState() => _ToastCardState();
}

class _ToastCardState extends State<_ToastCard>
    with SingleTickerProviderStateMixin {
  bool _expanded = false;
  Timer? _timer;
  late final AnimationController _controller;
  late final Animation<double> _fade;
  late final Animation<Offset> _slide;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 220),
    );
    _fade = CurvedAnimation(parent: _controller, curve: Curves.easeOut);
    _slide = Tween<Offset>(
      begin: const Offset(0, -0.15),
      end: Offset.zero,
    ).animate(CurvedAnimation(parent: _controller, curve: Curves.easeOutCubic));
    _controller.forward();
    _armAutoDismiss();
  }

  void _armAutoDismiss() {
    _timer?.cancel();
    if (_expanded) return;
    _timer = Timer(widget.duration, _close);
  }

  Future<void> _close() async {
    _timer?.cancel();
    if (!mounted) return;
    await _controller.reverse();
    if (mounted) widget.onDismiss();
  }

  void _toggleExpand() {
    setState(() {
      _expanded = !_expanded;
      if (_expanded) {
        _timer?.cancel();
      } else {
        _armAutoDismiss();
      }
    });
  }

  Color _bg(ColorScheme scheme) {
    switch (widget.type) {
      case AppToastType.error:
        return scheme.errorContainer;
      case AppToastType.success:
        return scheme.primaryContainer;
      case AppToastType.info:
        return scheme.surfaceContainerHigh;
    }
  }

  Color _fg(ColorScheme scheme) {
    switch (widget.type) {
      case AppToastType.error:
        return scheme.onErrorContainer;
      case AppToastType.success:
        return scheme.onPrimaryContainer;
      case AppToastType.info:
        return scheme.onSurface;
    }
  }

  IconData get _icon {
    switch (widget.type) {
      case AppToastType.error:
        return Icons.error_outline;
      case AppToastType.success:
        return Icons.check_circle_outline;
      case AppToastType.info:
        return Icons.info_outline;
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final media = MediaQuery.of(context);
    final bg = _bg(scheme);
    final fg = _fg(scheme);

    return Positioned(
      top: media.padding.top + 12,
      left: 16,
      right: 16,
      child: SlideTransition(
        position: _slide,
        child: FadeTransition(
          opacity: _fade,
          child: Material(
            color: Colors.transparent,
            child: Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 480),
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: bg,
                    borderRadius: BorderRadius.circular(12),
                    boxShadow: [
                      BoxShadow(
                        color: Colors.black.withValues(alpha: 0.18),
                        blurRadius: 12,
                        offset: const Offset(0, 4),
                      ),
                    ],
                  ),
                  child: InkWell(
                    borderRadius: BorderRadius.circular(12),
                    onTap: _toggleExpand,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(14, 12, 8, 12),
                      child: Row(
                        crossAxisAlignment: _expanded
                            ? CrossAxisAlignment.start
                            : CrossAxisAlignment.center,
                        children: [
                          Icon(_icon, color: fg, size: 22),
                          const SizedBox(width: 10),
                          Expanded(
                            child: AnimatedSize(
                              duration: const Duration(milliseconds: 200),
                              curve: Curves.easeOut,
                              alignment: Alignment.topLeft,
                              child: _expanded
                                  ? Column(
                                      crossAxisAlignment:
                                          CrossAxisAlignment.start,
                                      children: [
                                        Text(
                                          widget.message,
                                          style: TextStyle(
                                            color: fg,
                                            fontWeight: FontWeight.w600,
                                          ),
                                        ),
                                        if (widget.detail != widget.message) ...[
                                          const SizedBox(height: 8),
                                          SelectableText(
                                            widget.detail,
                                            style: TextStyle(
                                              color: fg.withValues(alpha: 0.9),
                                              fontSize: 13,
                                              height: 1.35,
                                            ),
                                          ),
                                        ] else ...[
                                          const SizedBox(height: 4),
                                          SelectableText(
                                            widget.detail,
                                            style: TextStyle(
                                              color: fg.withValues(alpha: 0.9),
                                              fontSize: 13,
                                              height: 1.35,
                                            ),
                                          ),
                                        ],
                                      ],
                                    )
                                  : Text(
                                      widget.message,
                                      maxLines: 2,
                                      overflow: TextOverflow.ellipsis,
                                      style: TextStyle(color: fg),
                                    ),
                            ),
                          ),
                          Icon(
                            _expanded
                                ? Icons.expand_less
                                : Icons.expand_more,
                            color: fg.withValues(alpha: 0.7),
                            size: 20,
                          ),
                          IconButton(
                            visualDensity: VisualDensity.compact,
                            onPressed: _close,
                            icon: Icon(Icons.close, color: fg, size: 20),
                            tooltip: context.tr('关闭'),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  @override
  void dispose() {
    _timer?.cancel();
    _controller.dispose();
    super.dispose();
  }
}
