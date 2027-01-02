import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';

class GroupJoinRequestsScreen extends ConsumerStatefulWidget {
  final int groupId;
  final String groupName;

  const GroupJoinRequestsScreen({
    super.key,
    required this.groupId,
    required this.groupName,
  });

  @override
  ConsumerState<GroupJoinRequestsScreen> createState() =>
      _GroupJoinRequestsScreenState();
}

class _GroupJoinRequestsScreenState
    extends ConsumerState<GroupJoinRequestsScreen> {
  List<GroupJoinRequestItem> _requests = [];
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() => _loading = true);
    try {
      final requests = await ref
          .read(chatRepositoryProvider)
          .getGroupJoinRequests(widget.groupId);
      if (mounted) setState(() => _requests = requests);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _review(GroupJoinRequestItem request, bool approve) async {
    try {
      await ref
          .read(chatRepositoryProvider)
          .reviewGroupJoinRequest(widget.groupId, request.userId, approve);
      await _load();
      if (mounted) {
        AppToast.success(
          context,
          approve ? context.tr('已同意入群申请') : context.tr('已拒绝入群申请'),
        );
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text('${context.tr('入群申请')} · ${widget.groupName}'),
        actions: [
          IconButton(
            tooltip: context.tr('刷新'),
            onPressed: _load,
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      body: _loading && _requests.isEmpty
          ? const Center(child: CircularProgressIndicator())
          : RefreshIndicator(
              onRefresh: _load,
              child: _requests.isEmpty
                  ? ListView(
                      physics: const AlwaysScrollableScrollPhysics(),
                      padding: const EdgeInsets.symmetric(vertical: 100),
                      children: [Center(child: Text(context.tr('暂无入群申请')))],
                    )
                  : ListView.builder(
                      physics: const AlwaysScrollableScrollPhysics(),
                      itemCount: _requests.length,
                      itemBuilder: (context, index) {
                        final request = _requests[index];
                        final time = DateFormat('yyyy-MM-dd HH:mm').format(
                          DateTime.fromMillisecondsSinceEpoch(
                            request.createdAt,
                          ),
                        );
                        return ListTile(
                          leading: AvatarWidget(label: request.username),
                          title: Text(request.username),
                          subtitle: Text('ID: ${request.userId} · $time'),
                          trailing: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              IconButton(
                                tooltip: context.tr('拒绝'),
                                icon: const Icon(Icons.close),
                                onPressed: () => _review(request, false),
                              ),
                              IconButton.filledTonal(
                                tooltip: context.tr('同意'),
                                icon: const Icon(Icons.check),
                                onPressed: () => _review(request, true),
                              ),
                            ],
                          ),
                        );
                      },
                    ),
            ),
    );
  }
}
