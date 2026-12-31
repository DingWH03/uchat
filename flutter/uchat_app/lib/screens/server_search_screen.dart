import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/app_toast.dart';

class ServerSearchScreen extends ConsumerStatefulWidget {
  final int peerId;
  final bool isGroup;
  final String peerName;
  final Map<int, String> memberNames;

  const ServerSearchScreen({
    super.key,
    required this.peerId,
    required this.isGroup,
    required this.peerName,
    this.memberNames = const {},
  });

  @override
  ConsumerState<ServerSearchScreen> createState() => _ServerSearchScreenState();
}

class _ServerSearchScreenState extends ConsumerState<ServerSearchScreen> {
  final _controller = TextEditingController();
  List<ChatMessageDto> _results = [];
  bool _loading = false;
  bool _hasMore = true;
  String? _error;
  String _query = '';

  Future<void> _search({bool more = false}) async {
    final query = _query.trim();
    if (query.isEmpty || (_loading && more)) return;
    setState(() {
      if (more) {
        _loading = true;
      } else {
        _loading = true;
        _error = null;
        _hasMore = true;
      }
    });
    try {
      final last = _results.isEmpty ? null : _results.last;
      final page = await ref
          .read(chatRepositoryProvider)
          .searchServerMessages(
            peerId: widget.peerId,
            isGroup: widget.isGroup,
            query: query,
            beforeTs: more ? last?.timestamp.toInt() : null,
            beforeId: more ? last?.messageId : null,
            limit: 50,
          );
      if (mounted) {
        setState(() {
          _results = more ? [..._results, ...page] : page;
          _hasMore = page.length >= 50;
          _loading = false;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _error = e.toString();
          _loading = false;
        });
        AppToast.error(context, context.tr('搜索失败'), detail: e.toString());
      }
    }
  }

  String _senderName(int id) {
    if (id == 0) return '未知';
    return widget.memberNames[id] ??
        (widget.isGroup ? '用户 $id' : widget.peerName);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text('${context.tr('服务端搜索')} · ${widget.peerName}'),
      ),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.all(12),
            child: TextField(
              controller: _controller,
              decoration: InputDecoration(
                hintText: context.tr('输入关键字搜索服务器...'),
                prefixIcon: const Icon(Icons.search),
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(24),
                ),
              ),
              textInputAction: TextInputAction.search,
              onSubmitted: (value) {
                setState(() {
                  _query = value;
                  _results = [];
                });
                _search();
              },
            ),
          ),
          if (_loading) const LinearProgressIndicator(minHeight: 2),
          Expanded(
            child: _error != null
                ? Center(child: Text(_error!))
                : _results.isEmpty && !_loading
                ? Center(child: Text(context.tr('输入关键字开始搜索')))
                : ListView.builder(
                    itemCount: _results.length + (_hasMore ? 1 : 0),
                    itemBuilder: (context, index) {
                      if (index >= _results.length) {
                        return Center(
                          child: TextButton(
                            onPressed: _loading
                                ? null
                                : () => _search(more: true),
                            child: Text(context.tr('加载更多')),
                          ),
                        );
                      }
                      final msg = _results[index];
                      final time = DateFormat('yyyy-MM-dd HH:mm').format(
                        DateTime.fromMillisecondsSinceEpoch(
                          msg.timestamp.toInt(),
                        ),
                      );
                      return ListTile(
                        title: Text(
                          msg.message,
                          maxLines: 3,
                          overflow: TextOverflow.ellipsis,
                        ),
                        subtitle: Text('${_senderName(msg.senderId)} · $time'),
                        onTap: () => showDialog<void>(
                          context: context,
                          builder: (context) => AlertDialog(
                            title: Text(_senderName(msg.senderId)),
                            content: SelectableText(msg.message),
                            actions: [
                              TextButton(
                                onPressed: () => Navigator.pop(context),
                                child: Text(context.tr('关闭')),
                              ),
                            ],
                          ),
                        ),
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }
}
