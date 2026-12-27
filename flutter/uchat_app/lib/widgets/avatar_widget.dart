import 'dart:io';

import 'package:material_ui/material_ui.dart';

class AvatarWidget extends StatelessWidget {
  final String? localPath;
  final String label;
  final double radius;

  const AvatarWidget({
    super.key,
    this.localPath,
    required this.label,
    this.radius = 24,
  });

  @override
  Widget build(BuildContext context) {
    final initial = label.isNotEmpty ? label.characters.first.toUpperCase() : '?';
    if (localPath != null && localPath!.isNotEmpty) {
      final file = File(localPath!);
      if (file.existsSync()) {
        return CircleAvatar(
          radius: radius,
          backgroundImage: FileImage(file),
        );
      }
    }
    return CircleAvatar(
      radius: radius,
      child: Text(
        initial,
        style: TextStyle(fontSize: radius * 0.7),
      ),
    );
  }
}
