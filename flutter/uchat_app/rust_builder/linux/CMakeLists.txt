# Flutter Linux plugin build for the Rust bridge (cargokit).
cmake_minimum_required(VERSION 3.10)
cmake_policy(SET CMP0079 NEW)

set(PROJECT_NAME "rust_lib_uchat_app")
project(${PROJECT_NAME} LANGUAGES CXX)

include("../cargokit/cmake/cargokit.cmake")
apply_cargokit(${PROJECT_NAME} ../../rust uchat_app_native "")

target_link_libraries(${BINARY_NAME} PRIVATE "${${PROJECT_NAME}_cargokit_lib}")

set(rust_lib_uchat_app_bundled_libraries
  "${${PROJECT_NAME}_cargokit_lib}"
  PARENT_SCOPE
)
