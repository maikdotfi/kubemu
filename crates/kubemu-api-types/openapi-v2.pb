
2.0

KubernetesunversionedBØòÓ
/api/‰·
coreget available API versions*getCoreAPIVersions2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJl
Q
200J
H
OKB
@
>#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIVersions

401

UnauthorizedRhttps¯
/api/v1/ÎË
core_v1get available resources*getCoreV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttpsÓ
/api/v1/configmaps◊
core_v1'list or watch objects of kind ConfigMap*#listCoreV1ConfigMapForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.core.v1.ConfigMapList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÌ
/api/v1/endpoints◊
core_v1'list or watch objects of kind Endpoints*#listCoreV1EndpointsForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.core.v1.EndpointsList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK⁄
/api/v1/events«‡
core_v1#list or watch objects of kind Event*listCoreV1EventForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*JX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.EventList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK∑
/api/v1/namespaces†¢
core_v1'list or watch objects of kind Namespace*listCoreV1Namespace2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.core.v1.NamespaceList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
"÷
core_v1create a Namespace*createCoreV1Namespace2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.NamespaceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J·
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Namespace
C
202<
:
Accepted.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
J 
#/parameters/pretty-tJGM1-ng≠!
)/api/v1/namespaces/{namespace}/configmapsˇ ¨
core_v1'list or watch objects of kind ConfigMap*listCoreV1NamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.core.v1.ConfigMapList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
"‡
core_v1create a ConfigMap*createCoreV1NamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.ConfigMapBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J·
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap
C
202<
:
Accepted.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
*£

core_v1delete collection of ConfigMap*)deleteCoreV1CollectionNamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngã*
0/api/v1/namespaces/{namespace}/configmaps/{name}÷)Û
core_v1read the specified ConfigMap*readCoreV1NamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
®
core_v1replace the specified ConfigMap* replaceCoreV1NamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.ConfigMapBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
*Ê
core_v1delete a ConfigMap*deleteCoreV1NamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
B 
core_v1(partially update the specified ConfigMap*patchCoreV1NamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
J6
42"0pathname of the ConfigMap"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng™!
(/api/v1/namespaces/{namespace}/endpoints˝ ¨
core_v1'list or watch objects of kind Endpoints*listCoreV1NamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.core.v1.EndpointsList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
"ﬁ
core_v1create Endpoints*createCoreV1NamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.EndpointsBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J·
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Endpoints
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Endpoints
C
202<
:
Accepted.
,
*#/definitions/io.k8s.api.core.v1.Endpoints

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
*£

core_v1delete collection of Endpoints*)deleteCoreV1CollectionNamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngà*
//api/v1/namespaces/{namespace}/endpoints/{name}‘)Û
core_v1read the specified Endpoints*readCoreV1NamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Endpoints

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
®
core_v1replace the specified Endpoints* replaceCoreV1NamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.EndpointsBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Endpoints
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Endpoints

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
*‰
core_v1delete Endpoints*deleteCoreV1NamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
B 
core_v1(partially update the specified Endpoints*patchCoreV1NamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Endpoints
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Endpoints

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
J6
42"0pathname of the Endpoints"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÚ 
%/api/v1/namespaces/{namespace}/events» ú
core_v1#list or watch objects of kind Event*listCoreV1NamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.EventList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
"≈
core_v1create an Event*createCoreV1NamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B<
:
8bodybody *(
&#/definitions/io.k8s.api.core.v1.EventBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J’
9
2002
0
OK*
(
&#/definitions/io.k8s.api.core.v1.Event
>
2017
5
Created*
(
&#/definitions/io.k8s.api.core.v1.Event
?
2028
6
Accepted*
(
&#/definitions/io.k8s.api.core.v1.Event

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
*ó

core_v1delete collection of Event*%deleteCoreV1CollectionNamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngº)
,/api/v1/namespaces/{namespace}/events/{name}ã)„
core_v1read the specified Event*readCoreV1NamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JT
9
2002
0
OK*
(
&#/definitions/io.k8s.api.core.v1.Event

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
ê
core_v1replace the specified Event*replaceCoreV1NamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B<
:
8bodybody *(
&#/definitions/io.k8s.api.core.v1.EventBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jî
9
2002
0
OK*
(
&#/definitions/io.k8s.api.core.v1.Event
>
2017
5
Created*
(
&#/definitions/io.k8s.api.core.v1.Event

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
*€
core_v1delete an Event*deleteCoreV1NamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
B∂
core_v1$partially update the specified Event*patchCoreV1NamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJî
9
2002
0
OK*
(
&#/definitions/io.k8s.api.core.v1.Event
>
2017
5
Created*
(
&#/definitions/io.k8s.api.core.v1.Event

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
J2
0.",pathname of the Event"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng·"
5/api/v1/namespaces/{namespace}/persistentvolumeclaimsß"‹
core_v13list or watch objects of kind PersistentVolumeClaim*)listCoreV1NamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJh
M
200F
D
OK>
<
:#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
"¥
core_v1create a PersistentVolumeClaim*+createCoreV1NamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BL
J
Hbodybody *8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÖ
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
N
201G
E
Created:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
O
202H
F
Accepted:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
*«

core_v1*delete collection of PersistentVolumeClaim*5deleteCoreV1CollectionNamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngı+
</api/v1/namespaces/{namespace}/persistentvolumeclaims/{name}¥+£
core_v1(read the specified PersistentVolumeClaim*)readCoreV1NamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Jd
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1

core_v1+replace the specified PersistentVolumeClaim*,replaceCoreV1NamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BL
J
Hbodybody *8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¥
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
N
201G
E
Created:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
*Ñ
core_v1delete a PersistentVolumeClaim*+deleteCoreV1NamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJµ
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
O
202H
F
Accepted:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
BÜ
core_v14partially update the specified PersistentVolumeClaim**patchCoreV1NamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ¥
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
N
201G
E
Created:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
JB
@>"<path!name of the PersistentVolumeClaim"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng•$
C/api/v1/namespaces/{namespace}/persistentvolumeclaims/{name}/status›#≥
core_v12read status of the specified PersistentVolumeClaim*/readCoreV1NamespacedPersistentVolumeClaimStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Jd
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
Ä
core_v15replace status of the specified PersistentVolumeClaim*2replaceCoreV1NamespacedPersistentVolumeClaimStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BL
J
Hbodybody *8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¥
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
N
201G
E
Created:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
Bñ
core_v1>partially update status of the specified PersistentVolumeClaim*0patchCoreV1NamespacedPersistentVolumeClaimStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ¥
I
200B
@
OK:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
N
201G
E
Created:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
JB
@>"<path!name of the PersistentVolumeClaim"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng” 
#/api/v1/namespaces/{namespace}/pods´ î
core_v1!list or watch objects of kind Pod*listCoreV1NamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJV
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.PodList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
"∂
core_v1create a Pod*createCoreV1NamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B:
8
6bodybody *&
$#/definitions/io.k8s.api.core.v1.PodBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jœ
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod
<
2015
3
Created(
&
$#/definitions/io.k8s.api.core.v1.Pod
=
2026
4
Accepted(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
*ë

core_v1delete collection of Pod*#deleteCoreV1CollectionNamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÈ(
*/api/v1/namespaces/{namespace}/pods/{name}∫(€
core_v1read the specified Pod*readCoreV1NamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JR
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
Ñ
core_v1replace the specified Pod*replaceCoreV1NamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B:
8
6bodybody *&
$#/definitions/io.k8s.api.core.v1.PodBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jê
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod
<
2015
3
Created(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
*™
core_v1delete a Pod*deleteCoreV1NamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJë
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod
=
2026
4
Accepted(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
B¨
core_v1"partially update the specified Pod*patchCoreV1NamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJê
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod
<
2015
3
Created(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J0
.,"*pathname of the Pod"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng˜
1/api/v1/namespaces/{namespace}/pods/{name}/attach¡ñ
core_v1%connect GET requests to attach of Pod*#connectCoreV1GetNamespacedPodAttach2*/*:*/*J7

200

OK
≤
string

401

UnauthorizedRhttpsj!
x-kubernetes-action
connect
jR
x-kubernetes-group-version-kind/-group: ""
kind: PodAttachOptions
version: v1
"ò
core_v1&connect POST requests to attach of Pod*$connectCoreV1PostNamespacedPodAttach2*/*:*/*J7

200

OK
≤
string

401

UnauthorizedRhttpsj!
x-kubernetes-action
connect
jR
x-kubernetes-group-version-kind/-group: ""
kind: PodAttachOptions
version: v1
J#!
#/parameters/container-_Q-EJ3nRJ=
;9"7pathname of the PodAttachOptions"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/stderr-26jJhFURJ
#/parameters/stdin-sEFnN3ISJ 
#/parameters/stdout-005YMKE6J
#/parameters/tty-g7MlET_lì
2/api/v1/namespaces/{namespace}/pods/{name}/binding‹"¥
core_v1create binding of a Pod* createCoreV1NamespacedPodBinding2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B>
<
:bodybody **
(#/definitions/io.k8s.api.core.v1.BindingJ€
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Binding
@
2019
7
Created,
*
(#/definitions/io.k8s.api.core.v1.Binding
A
202:
8
Accepted,
*
(#/definitions/io.k8s.api.core.v1.Binding

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jI
x-kubernetes-group-version-kind&$group: ""
kind: Binding
version: v1
Jû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†J&$
"#/parameters/fieldManager-Qy4HdaTWJ‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J4
20".pathname of the Binding"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngä
//api/v1/namespaces/{namespace}/pods/{name}/exec÷ê
core_v1#connect GET requests to exec of Pod*!connectCoreV1GetNamespacedPodExec2*/*:*/*J7

200

OK
≤
string

401

UnauthorizedRhttpsj!
x-kubernetes-action
connect
jP
x-kubernetes-group-version-kind-+group: ""
kind: PodExecOptions
version: v1
"í
core_v1$connect POST requests to exec of Pod*"connectCoreV1PostNamespacedPodExec2*/*:*/*J7

200

OK
≤
string

401

UnauthorizedRhttpsj!
x-kubernetes-action
connect
jP
x-kubernetes-group-version-kind-+group: ""
kind: PodExecOptions
version: v1
J!
#/parameters/command-Py3eQybpJ#!
#/parameters/container-i5dOmRiMJ;
97"5pathname of the PodExecOptions"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/stderr-W_1TNlWcJ
#/parameters/stdin-PSzNhyUCJ 
#/parameters/stdout--EZLRwV1J
#/parameters/tty-s0flW37O„
./api/v1/namespaces/{namespace}/pods/{name}/log∞÷
core_v1read log of the specified Pod*readCoreV1NamespacedPodLog2
text/plain2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J7

200

OK
≤
string

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J#!
#/parameters/container-1GeXxFDCJ 
#/parameters/follow-9OIXh_2RJ64
2#/parameters/insecureSkipTLSVerifyBackend-gM00jVbeJ$"
 #/parameters/limitBytes-zwd1RXucJ0
.,"*pathname of the Pod"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ" 
#/parameters/previous-1jxDPu3yJ&$
"#/parameters/sinceSeconds-vE2NLdnPJ 
#/parameters/stream-l-48cgXvJ#!
#/parameters/tailLines-9xQLWHMVJ$"
 #/parameters/timestamps-c17fW1w_ó
6/api/v1/namespaces/{namespace}/pods/{name}/portforward‹•
core_v1*connect GET requests to portforward of Pod*(connectCoreV1GetNamespacedPodPortforward2*/*:*/*J7

200

OK
≤
string

401

UnauthorizedRhttpsj!
x-kubernetes-action
connect
jW
x-kubernetes-group-version-kind42group: ""
kind: PodPortForwardOptions
version: v1
"ß
core_v1+connect POST requests to portforward of Pod*)connectCoreV1PostNamespacedPodPortforward2*/*:*/*J7

200

OK
≤
string

401

UnauthorizedRhttpsj!
x-kubernetes-action
connect
jW
x-kubernetes-group-version-kind42group: ""
kind: PodPortForwardOptions
version: v1
JB
@>"<path!name of the PodPortForwardOptions"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J
#/parameters/ports-91KROJmmÛ!
1/api/v1/namespaces/{namespace}/pods/{name}/statusΩ!Î
core_v1 read status of the specified Pod*readCoreV1NamespacedPodStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JR
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
î
core_v1#replace status of the specified Pod* replaceCoreV1NamespacedPodStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B:
8
6bodybody *&
$#/definitions/io.k8s.api.core.v1.PodBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jê
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod
<
2015
3
Created(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
Bº
core_v1,partially update status of the specified Pod*patchCoreV1NamespacedPodStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJê
7
2000
.
OK(
&
$#/definitions/io.k8s.api.core.v1.Pod
<
2015
3
Created(
&
$#/definitions/io.k8s.api.core.v1.Pod

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J0
.,"*pathname of the Pod"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÄ!
&/api/v1/namespaces/{namespace}/secrets’ †
core_v1$list or watch objects of kind Secret*listCoreV1NamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJY
>
2007
5
OK/
-
+#/definitions/io.k8s.api.core.v1.SecretList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
"À
core_v1create a Secret*createCoreV1NamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B=
;
9bodybody *)
'#/definitions/io.k8s.api.core.v1.SecretBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jÿ
:
2003
1
OK+
)
'#/definitions/io.k8s.api.core.v1.Secret
?
2018
6
Created+
)
'#/definitions/io.k8s.api.core.v1.Secret
@
2029
7
Accepted+
)
'#/definitions/io.k8s.api.core.v1.Secret

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
*ö

core_v1delete collection of Secret*&deleteCoreV1CollectionNamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngœ)
-/api/v1/namespaces/{namespace}/secrets/{name}ù)Á
core_v1read the specified Secret*readCoreV1NamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JU
:
2003
1
OK+
)
'#/definitions/io.k8s.api.core.v1.Secret

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
ñ
core_v1replace the specified Secret*replaceCoreV1NamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B=
;
9bodybody *)
'#/definitions/io.k8s.api.core.v1.SecretBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jñ
:
2003
1
OK+
)
'#/definitions/io.k8s.api.core.v1.Secret
?
2018
6
Created+
)
'#/definitions/io.k8s.api.core.v1.Secret

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
*›
core_v1delete a Secret*deleteCoreV1NamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
Bª
core_v1%partially update the specified Secret*patchCoreV1NamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJñ
:
2003
1
OK+
)
'#/definitions/io.k8s.api.core.v1.Secret
?
2018
6
Created+
)
'#/definitions/io.k8s.api.core.v1.Secret

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
J3
1/"-pathname of the Secret"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng¯!
./api/v1/namespaces/{namespace}/serviceaccounts≈!¿
core_v1,list or watch objects of kind ServiceAccount*"listCoreV1NamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJa
F
200?
=
OK7
5
3#/definitions/io.k8s.api.core.v1.ServiceAccountList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
"É
core_v1create a ServiceAccount*$createCoreV1NamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BE
C
Abodybody *1
/#/definitions/io.k8s.api.core.v1.ServiceAccountBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J
B
200;
9
OK3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount
G
201@
>
Created3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount
H
202A
?
Accepted3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
*≤

core_v1#delete collection of ServiceAccount*.deleteCoreV1CollectionNamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng€*
5/api/v1/namespaces/{namespace}/serviceaccounts/{name}°*á
core_v1!read the specified ServiceAccount*"readCoreV1NamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J]
B
200;
9
OK3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
∆
core_v1$replace the specified ServiceAccount*%replaceCoreV1NamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BE
C
Abodybody *1
/#/definitions/io.k8s.api.core.v1.ServiceAccountBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¶
B
200;
9
OK3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount
G
201@
>
Created3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
*·
core_v1delete a ServiceAccount*$deleteCoreV1NamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJß
B
200;
9
OK3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount
H
202A
?
Accepted3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
B„
core_v1-partially update the specified ServiceAccount*#patchCoreV1NamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ¶
B
200;
9
OK3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount
G
201@
>
Created3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
J;
97"5pathname of the ServiceAccount"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngá
;/api/v1/namespaces/{namespace}/serviceaccounts/{name}/token«"ö
core_v1 create token of a ServiceAccount*)createCoreV1NamespacedServiceAccountToken2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BM
K
Ibodybody *9
7#/definitions/io.k8s.api.authentication.v1.TokenRequestJà
J
200C
A
OK;
9
7#/definitions/io.k8s.api.authentication.v1.TokenRequest
O
201H
F
Created;
9
7#/definitions/io.k8s.api.authentication.v1.TokenRequest
P
202I
G
Accepted;
9
7#/definitions/io.k8s.api.authentication.v1.TokenRequest

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
ja
x-kubernetes-group-version-kind><group: authentication.k8s.io
kind: TokenRequest
version: v1
Jû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†J&$
"#/parameters/fieldManager-Qy4HdaTWJ‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J9
75"3pathname of the TokenRequest"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngè!
'/api/v1/namespaces/{namespace}/services„ §
core_v1%list or watch objects of kind Service*listCoreV1NamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJZ
?
2008
6
OK0
.
,#/definitions/io.k8s.api.core.v1.ServiceList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
"“
core_v1create a Service*createCoreV1NamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B>
<
:bodybody **
(#/definitions/io.k8s.api.core.v1.ServiceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J€
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service
@
2019
7
Created,
*
(#/definitions/io.k8s.api.core.v1.Service
A
202:
8
Accepted,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
*ù

core_v1delete collection of Service*'deleteCoreV1CollectionNamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng¡)
./api/v1/namespaces/{namespace}/services/{name}é)Î
core_v1read the specified Service*readCoreV1NamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JV
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
ú
core_v1replace the specified Service*replaceCoreV1NamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B>
<
:bodybody **
(#/definitions/io.k8s.api.core.v1.ServiceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jò
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service
@
2019
7
Created,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
*æ
core_v1delete a Service*deleteCoreV1NamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJô
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service
A
202:
8
Accepted,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
B¿
core_v1&partially update the specified Service*patchCoreV1NamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJò
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service
@
2019
7
Created,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
J4
20".pathname of the Service"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng∑"
5/api/v1/namespaces/{namespace}/services/{name}/status˝!˚
core_v1$read status of the specified Service*!readCoreV1NamespacedServiceStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JV
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
¨
core_v1'replace status of the specified Service*$replaceCoreV1NamespacedServiceStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B>
<
:bodybody **
(#/definitions/io.k8s.api.core.v1.ServiceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jò
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service
@
2019
7
Created,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
B–
core_v10partially update status of the specified Service*"patchCoreV1NamespacedServiceStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJò
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.Service
@
2019
7
Created,
*
(#/definitions/io.k8s.api.core.v1.Service

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
J4
20".pathname of the Service"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngß)
/api/v1/namespaces/{name}â)È
core_v1read the specified Namespace*readCoreV1Namespace2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
û
core_v1replace the specified Namespace*replaceCoreV1Namespace2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.NamespaceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
*‹
core_v1delete a Namespace*deleteCoreV1Namespace2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
B¿
core_v1(partially update the specified Namespace*patchCoreV1Namespace2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
J6
42"0pathname of the Namespace"name*stringòJ 
#/parameters/pretty-tJGM1-ng∂
"/api/v1/namespaces/{name}/finalizeèä
core_v1+replace finalize of the specified Namespace*replaceCoreV1NamespaceFinalize2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.NamespaceJú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
Jû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†J&$
"#/parameters/fieldManager-Qy4HdaTWJ‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J6
42"0pathname of the Namespace"name*stringòJ 
#/parameters/pretty-tJGM1-ngˇ!
 /api/v1/namespaces/{name}/status⁄!˘
core_v1&read status of the specified Namespace*readCoreV1NamespaceStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
Æ
core_v1)replace status of the specified Namespace*replaceCoreV1NamespaceStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.core.v1.NamespaceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
B–
core_v12partially update status of the specified Namespace*patchCoreV1NamespaceStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.core.v1.Namespace
B
201;
9
Created.
,
*#/definitions/io.k8s.api.core.v1.Namespace

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
J6
42"0pathname of the Namespace"name*stringòJ 
#/parameters/pretty-tJGM1-ngà 
/api/v1/nodesˆé
core_v1"list or watch objects of kind Node*listCoreV1Node2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJW
<
2005
3
OK-
+
)#/definitions/io.k8s.api.core.v1.NodeList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
"≥
core_v1create a Node*createCoreV1Node2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B;
9
7bodybody *'
%#/definitions/io.k8s.api.core.v1.NodeBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J“
8
2001
/
OK)
'
%#/definitions/io.k8s.api.core.v1.Node
=
2016
4
Created)
'
%#/definitions/io.k8s.api.core.v1.Node
>
2027
5
Accepted)
'
%#/definitions/io.k8s.api.core.v1.Node

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
*ä

core_v1delete collection of Node*deleteCoreV1CollectionNode2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
J 
#/parameters/pretty-tJGM1-ng√(
/api/v1/nodes/{name}™(’
core_v1read the specified Node*readCoreV1Node2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JS
8
2001
/
OK)
'
%#/definitions/io.k8s.api.core.v1.Node

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
Ä
core_v1replace the specified Node*replaceCoreV1Node2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B;
9
7bodybody *'
%#/definitions/io.k8s.api.core.v1.NodeBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.core.v1.Node
=
2016
4
Created)
'
%#/definitions/io.k8s.api.core.v1.Node

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
*Õ
core_v1delete a Node*deleteCoreV1Node2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
Bß
core_v1#partially update the specified Node*patchCoreV1Node2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.core.v1.Node
=
2016
4
Created)
'
%#/definitions/io.k8s.api.core.v1.Node

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
J1
/-"+pathname of the Node"name*stringòJ 
#/parameters/pretty-tJGM1-ng™!
/api/v1/nodes/{name}/statusä!Â
core_v1!read status of the specified Node*readCoreV1NodeStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JS
8
2001
/
OK)
'
%#/definitions/io.k8s.api.core.v1.Node

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
ê
core_v1$replace status of the specified Node*replaceCoreV1NodeStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B;
9
7bodybody *'
%#/definitions/io.k8s.api.core.v1.NodeBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.core.v1.Node
=
2016
4
Created)
'
%#/definitions/io.k8s.api.core.v1.Node

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
B∑
core_v1-partially update status of the specified Node*patchCoreV1NodeStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.core.v1.Node
=
2016
4
Created)
'
%#/definitions/io.k8s.api.core.v1.Node

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
J1
/-"+pathname of the Node"name*stringòJ 
#/parameters/pretty-tJGM1-ng™
/api/v1/persistentvolumeclaimsá†
core_v13list or watch objects of kind PersistentVolumeClaim*/listCoreV1PersistentVolumeClaimForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jh
M
200F
D
OK>
<
:#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKº!
/api/v1/persistentvolumesû!æ
core_v1.list or watch objects of kind PersistentVolume*listCoreV1PersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJc
H
200A
?
OK9
7
5#/definitions/io.k8s.api.core.v1.PersistentVolumeList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
"á
core_v1create a PersistentVolume*createCoreV1PersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BG
E
Cbodybody *3
1#/definitions/io.k8s.api.core.v1.PersistentVolumeBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jˆ
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
I
201B
@
Created5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
J
202C
A
Accepted5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
*Æ

core_v1%delete collection of PersistentVolume*&deleteCoreV1CollectionPersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
J 
#/parameters/pretty-tJGM1-ng£*
 /api/v1/persistentvolumes/{name}˛)Ö
core_v1#read the specified PersistentVolume*readCoreV1PersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J_
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
»
core_v1&replace the specified PersistentVolume*replaceCoreV1PersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BG
E
Cbodybody *3
1#/definitions/io.k8s.api.core.v1.PersistentVolumeBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J™
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
I
201B
@
Created5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
*·
core_v1delete a PersistentVolume*deleteCoreV1PersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJ´
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
J
202C
A
Accepted5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
B„
core_v1/partially update the specified PersistentVolume*patchCoreV1PersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ™
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
I
201B
@
Created5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
J=
;9"7pathname of the PersistentVolume"name*stringòJ 
#/parameters/pretty-tJGM1-ngˆ"
'/api/v1/persistentvolumes/{name}/status "ï
core_v1-read status of the specified PersistentVolume* readCoreV1PersistentVolumeStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J_
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
ÿ
core_v10replace status of the specified PersistentVolume*#replaceCoreV1PersistentVolumeStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BG
E
Cbodybody *3
1#/definitions/io.k8s.api.core.v1.PersistentVolumeBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J™
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
I
201B
@
Created5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
BÛ
core_v19partially update status of the specified PersistentVolume*!patchCoreV1PersistentVolumeStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ™
D
200=
;
OK5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
I
201B
@
Created5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
J=
;9"7pathname of the PersistentVolume"name*stringòJ 
#/parameters/pretty-tJGM1-ng–
/api/v1/podsøÿ
core_v1!list or watch objects of kind Pod*listCoreV1PodForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*JV
;
2004
2
OK,
*
(#/definitions/io.k8s.api.core.v1.PodList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKﬂ
/api/v1/secretsÀ‰
core_v1$list or watch objects of kind Secret* listCoreV1SecretForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*JY
>
2007
5
OK/
-
+#/definitions/io.k8s.api.core.v1.SecretList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKá
/api/v1/serviceaccountsÎÑ
core_v1,list or watch objects of kind ServiceAccount*(listCoreV1ServiceAccountForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Ja
F
200?
=
OK7
5
3#/definitions/io.k8s.api.core.v1.ServiceAccountList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK‰
/api/v1/servicesœË
core_v1%list or watch objects of kind Service*!listCoreV1ServiceForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*JZ
?
2008
6
OK0
.
,#/definitions/io.k8s.api.core.v1.ServiceList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK€
/api/v1/watch/configmapsæ◊
core_v1uwatch individual changes to a list of ConfigMap. deprecated: use the 'watch' parameter with a list operation instead.*(watchCoreV1ConfigMapListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK⁄
/api/v1/watch/endpointsæ◊
core_v1uwatch individual changes to a list of Endpoints. deprecated: use the 'watch' parameter with a list operation instead.*(watchCoreV1EndpointsListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÀ
/api/v1/watch/events≤À
core_v1qwatch individual changes to a list of Event. deprecated: use the 'watch' parameter with a list operation instead.*$watchCoreV1EventListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÀ
/api/v1/watch/namespacesÆ«
core_v1uwatch individual changes to a list of Namespace. deprecated: use the 'watch' parameter with a list operation instead.*watchCoreV1NamespaceList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKë	
//api/v1/watch/namespaces/{namespace}/configmaps›—
core_v1uwatch individual changes to a list of ConfigMap. deprecated: use the 'watch' parameter with a list operation instead.*"watchCoreV1NamespacedConfigMapList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÑ

6/api/v1/watch/namespaces/{namespace}/configmaps/{name}…	Ö
core_v1∞watch changes to an object of kind ConfigMap. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1NamespacedConfigMap2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jK
x-kubernetes-group-version-kind(&group: ""
kind: ConfigMap
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ6
42"0pathname of the ConfigMap"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKê	
./api/v1/watch/namespaces/{namespace}/endpoints›—
core_v1uwatch individual changes to a list of Endpoints. deprecated: use the 'watch' parameter with a list operation instead.*"watchCoreV1NamespacedEndpointsList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÉ

5/api/v1/watch/namespaces/{namespace}/endpoints/{name}…	Ö
core_v1∞watch changes to an object of kind Endpoints. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1NamespacedEndpoints2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jK
x-kubernetes-group-version-kind(&group: ""
kind: Endpoints
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ6
42"0pathname of the Endpoints"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÅ	
+/api/v1/watch/namespaces/{namespace}/events—≈
core_v1qwatch individual changes to a list of Event. deprecated: use the 'watch' parameter with a list operation instead.*watchCoreV1NamespacedEventList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK	
2/api/v1/watch/namespaces/{namespace}/events/{name}π	˘
core_v1¨watch changes to an object of kind Event. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1NamespacedEvent2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jG
x-kubernetes-group-version-kind$"group: ""
kind: Event
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ2
0.",pathname of the Event"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK¬	
;/api/v1/watch/namespaces/{namespace}/persistentvolumeclaimsÇ	ˆ
core_v1Åwatch individual changes to a list of PersistentVolumeClaim. deprecated: use the 'watch' parameter with a list operation instead.*.watchCoreV1NamespacedPersistentVolumeClaimList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK¿

B/api/v1/watch/namespaces/{namespace}/persistentvolumeclaims/{name}˘	©
core_v1ºwatch changes to an object of kind PersistentVolumeClaim. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.**watchCoreV1NamespacedPersistentVolumeClaim2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJB
@>"<path!name of the PersistentVolumeClaim"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK˘
)/api/v1/watch/namespaces/{namespace}/podsÀø
core_v1owatch individual changes to a list of Pod. deprecated: use the 'watch' parameter with a list operation instead.*watchCoreV1NamespacedPodList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÊ	
0/api/v1/watch/namespaces/{namespace}/pods/{name}±	Û
core_v1™watch changes to an object of kind Pod. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1NamespacedPod2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ0
.,"*pathname of the Pod"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÖ	
,/api/v1/watch/namespaces/{namespace}/secrets‘»
core_v1rwatch individual changes to a list of Secret. deprecated: use the 'watch' parameter with a list operation instead.*watchCoreV1NamespacedSecretList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKı	
3/api/v1/watch/namespaces/{namespace}/secrets/{name}Ω	¸
core_v1≠watch changes to an object of kind Secret. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1NamespacedSecret2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ3
1/"-pathname of the Secret"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK•	
4/api/v1/watch/namespaces/{namespace}/serviceaccountsÏ‡
core_v1zwatch individual changes to a list of ServiceAccount. deprecated: use the 'watch' parameter with a list operation instead.*'watchCoreV1NamespacedServiceAccountList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKù

;/api/v1/watch/namespaces/{namespace}/serviceaccounts/{name}›	î
core_v1µwatch changes to an object of kind ServiceAccount. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*#watchCoreV1NamespacedServiceAccount2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ;
97"5pathname of the ServiceAccount"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKâ	
-/api/v1/watch/namespaces/{namespace}/services◊À
core_v1swatch individual changes to a list of Service. deprecated: use the 'watch' parameter with a list operation instead.* watchCoreV1NamespacedServiceList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK˙	
4/api/v1/watch/namespaces/{namespace}/services/{name}¡	ˇ
core_v1Æwatch changes to an object of kind Service. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1NamespacedService2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ4
20".pathname of the Service"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKæ	
/api/v1/watch/namespaces/{name}ö	˚
core_v1∞watch changes to an object of kind Namespace. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1Namespace2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jK
x-kubernetes-group-version-kind(&group: ""
kind: Namespace
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ6
42"0pathname of the Namespace"name*stringòJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK∑
/api/v1/watch/nodesü∏
core_v1pwatch individual changes to a list of Node. deprecated: use the 'watch' parameter with a list operation instead.*watchCoreV1NodeList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK•	
/api/v1/watch/nodes/{name}Ü	Ï
core_v1´watch changes to an object of kind Node. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1Node2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jF
x-kubernetes-group-version-kind#!group: ""
kind: Node
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ1
/-"+pathname of the Node"name*stringòJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKå	
$/api/v1/watch/persistentvolumeclaims„¸
core_v1Åwatch individual changes to a list of PersistentVolumeClaim. deprecated: use the 'watch' parameter with a list operation instead.*4watchCoreV1PersistentVolumeClaimListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jW
x-kubernetes-group-version-kind42group: ""
kind: PersistentVolumeClaim
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÁ
/api/v1/watch/persistentvolumes√‹
core_v1|watch individual changes to a list of PersistentVolume. deprecated: use the 'watch' parameter with a list operation instead.*watchCoreV1PersistentVolumeList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK·	
&/api/v1/watch/persistentvolumes/{name}∂	ê
core_v1∑watch changes to an object of kind PersistentVolume. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchCoreV1PersistentVolume2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jR
x-kubernetes-group-version-kind/-group: ""
kind: PersistentVolume
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ=
;9"7pathname of the PersistentVolume"name*stringòJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK√
/api/v1/watch/pods¨≈
core_v1owatch individual changes to a list of Pod. deprecated: use the 'watch' parameter with a list operation instead.*"watchCoreV1PodListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jE
x-kubernetes-group-version-kind" group: ""
kind: Pod
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKœ
/api/v1/watch/secretsµŒ
core_v1rwatch individual changes to a list of Secret. deprecated: use the 'watch' parameter with a list operation instead.*%watchCoreV1SecretListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jH
x-kubernetes-group-version-kind%#group: ""
kind: Secret
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÔ
/api/v1/watch/serviceaccountsÕÊ
core_v1zwatch individual changes to a list of ServiceAccount. deprecated: use the 'watch' parameter with a list operation instead.*-watchCoreV1ServiceAccountListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jP
x-kubernetes-group-version-kind-+group: ""
kind: ServiceAccount
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK”
/api/v1/watch/services∏—
core_v1swatch individual changes to a list of Service. deprecated: use the 'watch' parameter with a list operation instead.*&watchCoreV1ServiceListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jI
x-kubernetes-group-version-kind&$group: ""
kind: Service
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÏ
/apis/·ﬁ
apisget available API versions*getAPIVersions2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJm
R
200K
I
OKC
A
?#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroupList

401

UnauthorizedRhttpsê
/apis/apiextensions.k8s.io/Ì
apiextensionsget information of a group*getApiextensionsAPIGroup2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJi
N
200G
E
OK?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup

401

UnauthorizedRhttps†
/apis/apiextensions.k8s.io/v1/˝˙
apiextensions_v1get available resources*getApiextensionsV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttpsı$
7/apis/apiextensions.k8s.io/v1/customresourcedefinitionsπ$©
apiextensions_v16list or watch objects of kind CustomResourceDefinition*+listApiextensionsV1CustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJë
v
200o
m
OKg
e
c#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
"˚
apiextensions_v1!create a CustomResourceDefinition*-createApiextensionsV1CustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Bu
s
qbodybody *a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÄ
r
200k
i
OKc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition
w
201p
n
Createdc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition
x
202q
o
Acceptedc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
*Í

apiextensions_v1-delete collection of CustomResourceDefinition*7deleteApiextensionsV1CollectionCustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
J 
#/parameters/pretty-tJGM1-ngﬁ.
>/apis/apiextensions.k8s.io/v1/customresourcedefinitions/{name}õ.
apiextensions_v1+read the specified CustomResourceDefinition*+readApiextensionsV1CustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Jç
r
200k
i
OKc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
é
apiextensions_v1.replace the specified CustomResourceDefinition*.replaceApiextensionsV1CustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Bu
s
qbodybody *a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÜ
r
200k
i
OKc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition
w
201p
n
Createdc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
*≠
apiextensions_v1!delete a CustomResourceDefinition*-deleteApiextensionsV1CustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
B˚
apiextensions_v17partially update the specified CustomResourceDefinition*,patchApiextensionsV1CustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJÜ
r
200k
i
OKc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition
w
201p
n
Createdc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
JE
CA"?path$name of the CustomResourceDefinition"name*stringòJ 
#/parameters/pretty-tJGM1-ngÂ&
E/apis/apiextensions.k8s.io/v1/customresourcedefinitions/{name}/statusõ&Ä
apiextensions_v15read status of the specified CustomResourceDefinition*1readApiextensionsV1CustomResourceDefinitionStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Jç
r
200k
i
OKc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
û
apiextensions_v18replace status of the specified CustomResourceDefinition*4replaceApiextensionsV1CustomResourceDefinitionStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Bu
s
qbodybody *a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÜ
r
200k
i
OKc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition
w
201p
n
Createdc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
Bã
apiextensions_v1Apartially update status of the specified CustomResourceDefinition*2patchApiextensionsV1CustomResourceDefinitionStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJÜ
r
200k
i
OKc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition
w
201p
n
Createdc
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
JE
CA"?path$name of the CustomResourceDefinition"name*stringòJ 
#/parameters/pretty-tJGM1-ng¬	
=/apis/apiextensions.k8s.io/v1/watch/customresourcedefinitionsÄ	ô
apiextensions_v1Ñwatch individual changes to a list of CustomResourceDefinition. deprecated: use the 'watch' parameter with a list operation instead.*0watchApiextensionsV1CustomResourceDefinitionList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK√

D/apis/apiextensions.k8s.io/v1/watch/customresourcedefinitions/{name}˙	Ã
apiextensions_v1øwatch changes to an object of kind CustomResourceDefinition. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*,watchApiextensionsV1CustomResourceDefinition2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jl
x-kubernetes-group-version-kindIGgroup: apiextensions.k8s.io
kind: CustomResourceDefinition
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJE
CA"?path$name of the CustomResourceDefinition"name*stringòJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÓ
/apis/apps/ﬁ€
appsget information of a group*getAppsAPIGroup2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJi
N
200G
E
OK?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup

401

UnauthorizedRhttps˛
/apis/apps/v1/ÎË
apps_v1get available resources*getAppsV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttps£
!/apis/apps/v1/controllerrevisions˝ñ
apps_v10list or watch objects of kind ControllerRevision*,listAppsV1ControllerRevisionForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Je
J
200C
A
OK;
9
7#/definitions/io.k8s.api.apps.v1.ControllerRevisionList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKˆ
/apis/apps/v1/daemonsetsŸÚ
apps_v1'list or watch objects of kind DaemonSet*#listAppsV1DaemonSetForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.apps.v1.DaemonSetList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK˚
/apis/apps/v1/deployments›ˆ
apps_v1(list or watch objects of kind Deployment*$listAppsV1DeploymentForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J]
B
200;
9
OK3
1
/#/definitions/io.k8s.api.apps.v1.DeploymentList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK¿"
8/apis/apps/v1/namespaces/{namespace}/controllerrevisionsÉ"“
apps_v10list or watch objects of kind ControllerRevision*&listAppsV1NamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJe
J
200C
A
OK;
9
7#/definitions/io.k8s.api.apps.v1.ControllerRevisionList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
"°
apps_v1create a ControllerRevision*(createAppsV1NamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BI
G
Ebodybody *5
3#/definitions/io.k8s.api.apps.v1.ControllerRevisionBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¸
F
200?
=
OK7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision
K
201D
B
Created7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision
L
202E
C
Accepted7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
*¿

apps_v1'delete collection of ControllerRevision*2deleteAppsV1CollectionNamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÕ+
?/apis/apps/v1/namespaces/{namespace}/controllerrevisions/{name}â+ô
apps_v1%read the specified ControllerRevision*&readAppsV1NamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Ja
F
200?
=
OK7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
‡
apps_v1(replace the specified ControllerRevision*)replaceAppsV1NamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BI
G
Ebodybody *5
3#/definitions/io.k8s.api.apps.v1.ControllerRevisionBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÆ
F
200?
=
OK7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision
K
201D
B
Created7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
*É
apps_v1delete a ControllerRevision*(deleteAppsV1NamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
B˘
apps_v11partially update the specified ControllerRevision*'patchAppsV1NamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJÆ
F
200?
=
OK7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision
K
201D
B
Created7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
J?
=;"9pathname of the ControllerRevision"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngπ!
//apis/apps/v1/namespaces/{namespace}/daemonsetsÖ!Æ
apps_v1'list or watch objects of kind DaemonSet*listAppsV1NamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.apps.v1.DaemonSetList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
"‚
apps_v1create a DaemonSet*createAppsV1NamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.apps.v1.DaemonSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J·
=
2006
4
OK.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet
B
201;
9
Created.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet
C
202<
:
Accepted.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
*•

apps_v1delete collection of DaemonSet*)deleteAppsV1CollectionNamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngô*
6/apis/apps/v1/namespaces/{namespace}/daemonsets/{name}ﬁ)ı
apps_v1read the specified DaemonSet*readAppsV1NamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
™
apps_v1replace the specified DaemonSet* replaceAppsV1NamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.apps.v1.DaemonSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet
B
201;
9
Created.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
*Ë
apps_v1delete a DaemonSet*deleteAppsV1NamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
BÃ
apps_v1(partially update the specified DaemonSet*patchAppsV1NamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet
B
201;
9
Created.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
J6
42"0pathname of the DaemonSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÂ"
=/apis/apps/v1/namespaces/{namespace}/daemonsets/{name}/status£"Ö
apps_v1&read status of the specified DaemonSet*#readAppsV1NamespacedDaemonSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JX
=
2006
4
OK.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
∫
apps_v1)replace status of the specified DaemonSet*&replaceAppsV1NamespacedDaemonSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B@
>
<bodybody *,
*#/definitions/io.k8s.api.apps.v1.DaemonSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet
B
201;
9
Created.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
B‹
apps_v12partially update status of the specified DaemonSet*$patchAppsV1NamespacedDaemonSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJú
=
2006
4
OK.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet
B
201;
9
Created.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
J6
42"0pathname of the DaemonSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng»!
0/apis/apps/v1/namespaces/{namespace}/deploymentsì!≤
apps_v1(list or watch objects of kind Deployment*listAppsV1NamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ]
B
200;
9
OK3
1
/#/definitions/io.k8s.api.apps.v1.DeploymentList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
"È
apps_v1create a Deployment* createAppsV1NamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BA
?
=bodybody *-
+#/definitions/io.k8s.api.apps.v1.DeploymentBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J‰
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.Deployment
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.Deployment
D
202=
;
Accepted/
-
+#/definitions/io.k8s.api.apps.v1.Deployment

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
*®

apps_v1delete collection of Deployment**deleteAppsV1CollectionNamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng≠*
7/apis/apps/v1/namespaces/{namespace}/deployments/{name}Ò)˘
apps_v1read the specified Deployment*readAppsV1NamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JY
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.Deployment

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
∞
apps_v1 replace the specified Deployment*!replaceAppsV1NamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BA
?
=bodybody *-
+#/definitions/io.k8s.api.apps.v1.DeploymentBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.Deployment
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.Deployment

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
*Î
apps_v1delete a Deployment* deleteAppsV1NamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
B—
apps_v1)partially update the specified Deployment*patchAppsV1NamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.Deployment
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.Deployment

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
J7
53"1pathname of the Deployment"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng¸"
=/apis/apps/v1/namespaces/{namespace}/deployments/{name}/scale∫"ã
apps_v1&read scale of the specified Deployment*#readAppsV1NamespacedDeploymentScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J[
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
∆
apps_v1)replace scale of the specified Deployment*&replaceAppsV1NamespacedDeploymentScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BC
A
?bodybody */
-#/definitions/io.k8s.api.autoscaling.v1.ScaleBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¢
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale
E
201>
<
Created1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
BÂ
apps_v12partially update scale of the specified Deployment*$patchAppsV1NamespacedDeploymentScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ¢
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale
E
201>
<
Created1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
J2
0.",pathname of the Scale"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngˆ"
>/apis/apps/v1/namespaces/{namespace}/deployments/{name}/status≥"â
apps_v1'read status of the specified Deployment*$readAppsV1NamespacedDeploymentStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JY
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.Deployment

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
¿
apps_v1*replace status of the specified Deployment*'replaceAppsV1NamespacedDeploymentStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BA
?
=bodybody *-
+#/definitions/io.k8s.api.apps.v1.DeploymentBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.Deployment
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.Deployment

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
B·
apps_v13partially update status of the specified Deployment*%patchAppsV1NamespacedDeploymentStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.Deployment
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.Deployment

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
J7
53"1pathname of the Deployment"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng»!
0/apis/apps/v1/namespaces/{namespace}/replicasetsì!≤
apps_v1(list or watch objects of kind ReplicaSet*listAppsV1NamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ]
B
200;
9
OK3
1
/#/definitions/io.k8s.api.apps.v1.ReplicaSetList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
"È
apps_v1create a ReplicaSet* createAppsV1NamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BA
?
=bodybody *-
+#/definitions/io.k8s.api.apps.v1.ReplicaSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J‰
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet
D
202=
;
Accepted/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
*®

apps_v1delete collection of ReplicaSet**deleteAppsV1CollectionNamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng≠*
7/apis/apps/v1/namespaces/{namespace}/replicasets/{name}Ò)˘
apps_v1read the specified ReplicaSet*readAppsV1NamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JY
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
∞
apps_v1 replace the specified ReplicaSet*!replaceAppsV1NamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BA
?
=bodybody *-
+#/definitions/io.k8s.api.apps.v1.ReplicaSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
*Î
apps_v1delete a ReplicaSet* deleteAppsV1NamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
B—
apps_v1)partially update the specified ReplicaSet*patchAppsV1NamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
J7
53"1pathname of the ReplicaSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng¸"
=/apis/apps/v1/namespaces/{namespace}/replicasets/{name}/scale∫"ã
apps_v1&read scale of the specified ReplicaSet*#readAppsV1NamespacedReplicaSetScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J[
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
∆
apps_v1)replace scale of the specified ReplicaSet*&replaceAppsV1NamespacedReplicaSetScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BC
A
?bodybody */
-#/definitions/io.k8s.api.autoscaling.v1.ScaleBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¢
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale
E
201>
<
Created1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
BÂ
apps_v12partially update scale of the specified ReplicaSet*$patchAppsV1NamespacedReplicaSetScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ¢
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale
E
201>
<
Created1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
J2
0.",pathname of the Scale"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngˆ"
>/apis/apps/v1/namespaces/{namespace}/replicasets/{name}/status≥"â
apps_v1'read status of the specified ReplicaSet*$readAppsV1NamespacedReplicaSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JY
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
¿
apps_v1*replace status of the specified ReplicaSet*'replaceAppsV1NamespacedReplicaSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BA
?
=bodybody *-
+#/definitions/io.k8s.api.apps.v1.ReplicaSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
B·
apps_v13partially update status of the specified ReplicaSet*%patchAppsV1NamespacedReplicaSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJû
>
2007
5
OK/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet
C
201<
:
Created/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
J7
53"1pathname of the ReplicaSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng◊!
1/apis/apps/v1/namespaces/{namespace}/statefulsets°!∂
apps_v1)list or watch objects of kind StatefulSet*listAppsV1NamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ^
C
200<
:
OK4
2
0#/definitions/io.k8s.api.apps.v1.StatefulSetList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
"
apps_v1create a StatefulSet*!createAppsV1NamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BB
@
>bodybody *.
,#/definitions/io.k8s.api.apps.v1.StatefulSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÁ
?
2008
6
OK0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet
D
201=
;
Created0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet
E
202>
<
Accepted0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
*´

apps_v1 delete collection of StatefulSet*+deleteAppsV1CollectionNamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng¡*
8/apis/apps/v1/namespaces/{namespace}/statefulsets/{name}Ñ*˝
apps_v1read the specified StatefulSet*readAppsV1NamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JZ
?
2008
6
OK0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
∂
apps_v1!replace the specified StatefulSet*"replaceAppsV1NamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BB
@
>bodybody *.
,#/definitions/io.k8s.api.apps.v1.StatefulSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J†
?
2008
6
OK0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet
D
201=
;
Created0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
*Ó
apps_v1delete a StatefulSet*!deleteAppsV1NamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
B÷
apps_v1*partially update the specified StatefulSet* patchAppsV1NamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ†
?
2008
6
OK0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet
D
201=
;
Created0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
J8
64"2pathname of the StatefulSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÉ#
>/apis/apps/v1/namespaces/{namespace}/statefulsets/{name}/scale¿"ç
apps_v1'read scale of the specified StatefulSet*$readAppsV1NamespacedStatefulSetScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J[
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
»
apps_v1*replace scale of the specified StatefulSet*'replaceAppsV1NamespacedStatefulSetScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BC
A
?bodybody */
-#/definitions/io.k8s.api.autoscaling.v1.ScaleBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¢
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale
E
201>
<
Created1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
BÁ
apps_v13partially update scale of the specified StatefulSet*%patchAppsV1NamespacedStatefulSetScale2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ¢
@
2009
7
OK1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale
E
201>
<
Created1
/
-#/definitions/io.k8s.api.autoscaling.v1.Scale

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jP
x-kubernetes-group-version-kind-+group: autoscaling
kind: Scale
version: v1
J2
0.",pathname of the Scale"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngá#
?/apis/apps/v1/namespaces/{namespace}/statefulsets/{name}/status√"ç
apps_v1(read status of the specified StatefulSet*%readAppsV1NamespacedStatefulSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JZ
?
2008
6
OK0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
∆
apps_v1+replace status of the specified StatefulSet*(replaceAppsV1NamespacedStatefulSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BB
@
>bodybody *.
,#/definitions/io.k8s.api.apps.v1.StatefulSetBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J†
?
2008
6
OK0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet
D
201=
;
Created0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
BÊ
apps_v14partially update status of the specified StatefulSet*&patchAppsV1NamespacedStatefulSetStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ†
?
2008
6
OK0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet
D
201=
;
Created0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
J8
64"2pathname of the StatefulSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng˚
/apis/apps/v1/replicasets›ˆ
apps_v1(list or watch objects of kind ReplicaSet*$listAppsV1ReplicaSetForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J]
B
200;
9
OK3
1
/#/definitions/io.k8s.api.apps.v1.ReplicaSetList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÄ
/apis/apps/v1/statefulsets·˙
apps_v1)list or watch objects of kind StatefulSet*%listAppsV1StatefulSetForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J^
C
200<
:
OK4
2
0#/definitions/io.k8s.api.apps.v1.StatefulSetList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKá	
'/apis/apps/v1/watch/controllerrevisions€Ù
apps_v1~watch individual changes to a list of ControllerRevision. deprecated: use the 'watch' parameter with a list operation instead.*1watchAppsV1ControllerRevisionListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK„
/apis/apps/v1/watch/daemonsets¿Ÿ
apps_v1uwatch individual changes to a list of DaemonSet. deprecated: use the 'watch' parameter with a list operation instead.*(watchAppsV1DaemonSetListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÁ
/apis/apps/v1/watch/deployments√‹
apps_v1vwatch individual changes to a list of Deployment. deprecated: use the 'watch' parameter with a list operation instead.*)watchAppsV1DeploymentListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKΩ	
>/apis/apps/v1/watch/namespaces/{namespace}/controllerrevisions˙Ó
apps_v1~watch individual changes to a list of ControllerRevision. deprecated: use the 'watch' parameter with a list operation instead.*+watchAppsV1NamespacedControllerRevisionList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKπ

E/apis/apps/v1/watch/namespaces/{namespace}/controllerrevisions/{name}Ô	¢
apps_v1πwatch changes to an object of kind ControllerRevision. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*'watchAppsV1NamespacedControllerRevision2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jV
x-kubernetes-group-version-kind31group: apps
kind: ControllerRevision
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ?
=;"9pathname of the ControllerRevision"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKô	
5/apis/apps/v1/watch/namespaces/{namespace}/daemonsetsﬂ”
apps_v1uwatch individual changes to a list of DaemonSet. deprecated: use the 'watch' parameter with a list operation instead.*"watchAppsV1NamespacedDaemonSetList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKå

</apis/apps/v1/watch/namespaces/{namespace}/daemonsets/{name}À	á
apps_v1∞watch changes to an object of kind DaemonSet. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchAppsV1NamespacedDaemonSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jM
x-kubernetes-group-version-kind*(group: apps
kind: DaemonSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ6
42"0pathname of the DaemonSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKù	
6/apis/apps/v1/watch/namespaces/{namespace}/deployments‚÷
apps_v1vwatch individual changes to a list of Deployment. deprecated: use the 'watch' parameter with a list operation instead.*#watchAppsV1NamespacedDeploymentList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKë

=/apis/apps/v1/watch/namespaces/{namespace}/deployments/{name}œ	ä
apps_v1±watch changes to an object of kind Deployment. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchAppsV1NamespacedDeployment2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jN
x-kubernetes-group-version-kind+)group: apps
kind: Deployment
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ7
53"1pathname of the Deployment"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKù	
6/apis/apps/v1/watch/namespaces/{namespace}/replicasets‚÷
apps_v1vwatch individual changes to a list of ReplicaSet. deprecated: use the 'watch' parameter with a list operation instead.*#watchAppsV1NamespacedReplicaSetList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKë

=/apis/apps/v1/watch/namespaces/{namespace}/replicasets/{name}œ	ä
apps_v1±watch changes to an object of kind ReplicaSet. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchAppsV1NamespacedReplicaSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ7
53"1pathname of the ReplicaSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK°	
7/apis/apps/v1/watch/namespaces/{namespace}/statefulsetsÂŸ
apps_v1wwatch individual changes to a list of StatefulSet. deprecated: use the 'watch' parameter with a list operation instead.*$watchAppsV1NamespacedStatefulSetList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKñ

>/apis/apps/v1/watch/namespaces/{namespace}/statefulsets/{name}”	ç
apps_v1≤watch changes to an object of kind StatefulSet. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.* watchAppsV1NamespacedStatefulSet2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ8
64"2pathname of the StatefulSet"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÁ
/apis/apps/v1/watch/replicasets√‹
apps_v1vwatch individual changes to a list of ReplicaSet. deprecated: use the 'watch' parameter with a list operation instead.*)watchAppsV1ReplicaSetListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jN
x-kubernetes-group-version-kind+)group: apps
kind: ReplicaSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÎ
 /apis/apps/v1/watch/statefulsets∆ﬂ
apps_v1wwatch individual changes to a list of StatefulSet. deprecated: use the 'watch' parameter with a list operation instead.**watchAppsV1StatefulSetListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jO
x-kubernetes-group-version-kind,*group: apps
kind: StatefulSet
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKê
/apis/authorization.k8s.io/Ì
authorizationget information of a group*getAuthorizationAPIGroup2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJi
N
200G
E
OK?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup

401

UnauthorizedRhttps†
/apis/authorization.k8s.io/v1/˝˙
authorization_v1get available resources*getAuthorizationV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttps‡
6/apis/authorization.k8s.io/v1/selfsubjectaccessreviews•"ÿ
authorization_v1 create a SelfSubjectAccessReview*,createAuthorizationV1SelfSubjectAccessReview2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BW
U
Sbodybody *C
A#/definitions/io.k8s.api.authorization.v1.SelfSubjectAccessReviewJ¶
T
200M
K
OKE
C
A#/definitions/io.k8s.api.authorization.v1.SelfSubjectAccessReview
Y
201R
P
CreatedE
C
A#/definitions/io.k8s.api.authorization.v1.SelfSubjectAccessReview
Z
202S
Q
AcceptedE
C
A#/definitions/io.k8s.api.authorization.v1.SelfSubjectAccessReview

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jk
x-kubernetes-group-version-kindHFgroup: authorization.k8s.io
kind: SelfSubjectAccessReview
version: v1
Jû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†J&$
"#/parameters/fieldManager-Qy4HdaTWJ‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J 
#/parameters/pretty-tJGM1-ngÿ
5/apis/authorization.k8s.io/v1/selfsubjectrulesreviewsû"—
authorization_v1create a SelfSubjectRulesReview*+createAuthorizationV1SelfSubjectRulesReview2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BV
T
Rbodybody *B
@#/definitions/io.k8s.api.authorization.v1.SelfSubjectRulesReviewJ£
S
200L
J
OKD
B
@#/definitions/io.k8s.api.authorization.v1.SelfSubjectRulesReview
X
201Q
O
CreatedD
B
@#/definitions/io.k8s.api.authorization.v1.SelfSubjectRulesReview
Y
202R
P
AcceptedD
B
@#/definitions/io.k8s.api.authorization.v1.SelfSubjectRulesReview

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jj
x-kubernetes-group-version-kindGEgroup: authorization.k8s.io
kind: SelfSubjectRulesReview
version: v1
Jû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†J&$
"#/parameters/fieldManager-Qy4HdaTWJ‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J 
#/parameters/pretty-tJGM1-ngÒ
/apis/batch/‡›
batchget information of a group*getBatchAPIGroup2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJi
N
200G
E
OK?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup

401

UnauthorizedRhttpsÅ
/apis/batch/v1/ÌÍ
batch_v1get available resources*getBatchV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttpsÒ
/apis/batch/v1/cronjobs’Ó
batch_v1%list or watch objects of kind CronJob*"listBatchV1CronJobForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J[
@
2009
7
OK1
/
-#/definitions/io.k8s.api.batch.v1.CronJobList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK›
/apis/batch/v1/jobs≈ﬁ
batch_v1!list or watch objects of kind Job*listBatchV1JobForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*JW
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.JobList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK™!
./apis/batch/v1/namespaces/{namespace}/cronjobs˜ ™
batch_v1%list or watch objects of kind CronJob*listBatchV1NamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ[
@
2009
7
OK1
/
-#/definitions/io.k8s.api.batch.v1.CronJobList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
"€
batch_v1create a CronJob*createBatchV1NamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B?
=
;bodybody *+
)#/definitions/io.k8s.api.batch.v1.CronJobBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jﬁ
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.CronJob
A
201:
8
Created-
+
)#/definitions/io.k8s.api.batch.v1.CronJob
B
202;
9
Accepted-
+
)#/definitions/io.k8s.api.batch.v1.CronJob

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
*¢

batch_v1delete collection of CronJob*(deleteBatchV1CollectionNamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÑ*
5/apis/batch/v1/namespaces/{namespace}/cronjobs/{name} )Ò
batch_v1read the specified CronJob*readBatchV1NamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JW
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.CronJob

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
§
batch_v1replace the specified CronJob*replaceBatchV1NamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B?
=
;bodybody *+
)#/definitions/io.k8s.api.batch.v1.CronJobBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jö
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.CronJob
A
201:
8
Created-
+
)#/definitions/io.k8s.api.batch.v1.CronJob

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
*Â
batch_v1delete a CronJob*deleteBatchV1NamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
B«
batch_v1&partially update the specified CronJob*patchBatchV1NamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJö
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.CronJob
A
201:
8
Created-
+
)#/definitions/io.k8s.api.batch.v1.CronJob

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
J4
20".pathname of the CronJob"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng”"
</apis/batch/v1/namespaces/{namespace}/cronjobs/{name}/statusí"Å
batch_v1$read status of the specified CronJob*"readBatchV1NamespacedCronJobStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JW
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.CronJob

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
¥
batch_v1'replace status of the specified CronJob*%replaceBatchV1NamespacedCronJobStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B?
=
;bodybody *+
)#/definitions/io.k8s.api.batch.v1.CronJobBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jö
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.CronJob
A
201:
8
Created-
+
)#/definitions/io.k8s.api.batch.v1.CronJob

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
B◊
batch_v10partially update status of the specified CronJob*#patchBatchV1NamespacedCronJobStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJö
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.CronJob
A
201:
8
Created-
+
)#/definitions/io.k8s.api.batch.v1.CronJob

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
J4
20".pathname of the CronJob"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÓ 
*/apis/batch/v1/namespaces/{namespace}/jobsø ö
batch_v1!list or watch objects of kind Job*listBatchV1NamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJW
<
2005
3
OK-
+
)#/definitions/io.k8s.api.batch.v1.JobList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
"ø
batch_v1create a Job*createBatchV1NamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B;
9
7bodybody *'
%#/definitions/io.k8s.api.batch.v1.JobBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J“
8
2001
/
OK)
'
%#/definitions/io.k8s.api.batch.v1.Job
=
2016
4
Created)
'
%#/definitions/io.k8s.api.batch.v1.Job
>
2027
5
Accepted)
'
%#/definitions/io.k8s.api.batch.v1.Job

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
*ñ

batch_v1delete collection of Job*$deleteBatchV1CollectionNamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng¥)
1/apis/batch/v1/namespaces/{namespace}/jobs/{name}˛(·
batch_v1read the specified Job*readBatchV1NamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JS
8
2001
/
OK)
'
%#/definitions/io.k8s.api.batch.v1.Job

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
å
batch_v1replace the specified Job*replaceBatchV1NamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B;
9
7bodybody *'
%#/definitions/io.k8s.api.batch.v1.JobBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.batch.v1.Job
=
2016
4
Created)
'
%#/definitions/io.k8s.api.batch.v1.Job

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
*Ÿ
batch_v1delete a Job*deleteBatchV1NamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
B≥
batch_v1"partially update the specified Job*patchBatchV1NamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.batch.v1.Job
=
2016
4
Created)
'
%#/definitions/io.k8s.api.batch.v1.Job

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
J0
.,"*pathname of the Job"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngè"
8/apis/batch/v1/namespaces/{namespace}/jobs/{name}/status“!Ò
batch_v1 read status of the specified Job*readBatchV1NamespacedJobStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*JS
8
2001
/
OK)
'
%#/definitions/io.k8s.api.batch.v1.Job

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
ú
batch_v1#replace status of the specified Job*!replaceBatchV1NamespacedJobStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B;
9
7bodybody *'
%#/definitions/io.k8s.api.batch.v1.JobBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†Jí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.batch.v1.Job
=
2016
4
Created)
'
%#/definitions/io.k8s.api.batch.v1.Job

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
B√
batch_v1,partially update status of the specified Job*patchBatchV1NamespacedJobStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJí
8
2001
/
OK)
'
%#/definitions/io.k8s.api.batch.v1.Job
=
2016
4
Created)
'
%#/definitions/io.k8s.api.batch.v1.Job

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
J0
.,"*pathname of the Job"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngﬂ
/apis/batch/v1/watch/cronjobsΩ÷
batch_v1swatch individual changes to a list of CronJob. deprecated: use the 'watch' parameter with a list operation instead.*'watchBatchV1CronJobListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKœ
/apis/batch/v1/watch/jobs± 
batch_v1owatch individual changes to a list of Job. deprecated: use the 'watch' parameter with a list operation instead.*#watchBatchV1JobListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKï	
4/apis/batch/v1/watch/namespaces/{namespace}/cronjobs‹–
batch_v1swatch individual changes to a list of CronJob. deprecated: use the 'watch' parameter with a list operation instead.*!watchBatchV1NamespacedCronJobList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÜ

;/apis/batch/v1/watch/namespaces/{namespace}/cronjobs/{name}∆	Ñ
batch_v1Æwatch changes to an object of kind CronJob. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchBatchV1NamespacedCronJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jL
x-kubernetes-group-version-kind)'group: batch
kind: CronJob
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ4
20".pathname of the CronJob"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÖ	
0/apis/batch/v1/watch/namespaces/{namespace}/jobs–ƒ
batch_v1owatch individual changes to a list of Job. deprecated: use the 'watch' parameter with a list operation instead.*watchBatchV1NamespacedJobList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÚ	
7/apis/batch/v1/watch/namespaces/{namespace}/jobs/{name}∂	¯
batch_v1™watch changes to an object of kind Job. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchBatchV1NamespacedJob2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jH
x-kubernetes-group-version-kind%#group: batch
kind: Job
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ0
.,"*pathname of the Job"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÑ
/apis/discovery.k8s.io/ËÂ
	discoveryget information of a group*getDiscoveryAPIGroup2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJi
N
200G
E
OK?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup

401

UnauthorizedRhttpsî
/apis/discovery.k8s.io/v1/ıÚ
discovery_v1get available resources*getDiscoveryV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttps±
(/apis/discovery.k8s.io/v1/endpointslicesÑù
discovery_v1+list or watch objects of kind EndpointSlice*,listDiscoveryV1EndpointSliceForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Je
J
200C
A
OK;
9
7#/definitions/io.k8s.api.discovery.v1.EndpointSliceList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK›"
?/apis/discovery.k8s.io/v1/namespaces/{namespace}/endpointslicesô"Ÿ
discovery_v1+list or watch objects of kind EndpointSlice*&listDiscoveryV1NamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJe
J
200C
A
OK;
9
7#/definitions/io.k8s.api.discovery.v1.EndpointSliceList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
"©
discovery_v1create an EndpointSlice*(createDiscoveryV1NamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BI
G
Ebodybody *5
3#/definitions/io.k8s.api.discovery.v1.EndpointSliceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¸
F
200?
=
OK7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice
K
201D
B
Created7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice
L
202E
C
Accepted7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
*«

discovery_v1"delete collection of EndpointSlice*2deleteDiscoveryV1CollectionNamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÏ+
F/apis/discovery.k8s.io/v1/namespaces/{namespace}/endpointslices/{name}°+†
discovery_v1 read the specified EndpointSlice*&readDiscoveryV1NamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Ja
F
200?
=
OK7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice

401

UnauthorizedRhttpsj
x-kubernetes-actionget
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
Á
discovery_v1#replace the specified EndpointSlice*)replaceDiscoveryV1NamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BI
G
Ebodybody *5
3#/definitions/io.k8s.api.discovery.v1.EndpointSliceBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÆ
F
200?
=
OK7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice
K
201D
B
Created7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice

401

UnauthorizedRhttpsj
x-kubernetes-actionput
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
*ã
discovery_v1delete an EndpointSlice*(deleteDiscoveryV1NamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
BÄ
discovery_v1,partially update the specified EndpointSlice*'patchDiscoveryV1NamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJÆ
F
200?
=
OK7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice
K
201D
B
Created7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
J:
86"4pathname of the EndpointSlice"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngï	
./apis/discovery.k8s.io/v1/watch/endpointslices‚˚
discovery_v1ywatch individual changes to a list of EndpointSlice. deprecated: use the 'watch' parameter with a list operation instead.*1watchDiscoveryV1EndpointSliceListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÀ	
E/apis/discovery.k8s.io/v1/watch/namespaces/{namespace}/endpointslicesÅ	ı
discovery_v1ywatch individual changes to a list of EndpointSlice. deprecated: use the 'watch' parameter with a list operation instead.*+watchDiscoveryV1NamespacedEndpointSliceList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK¬

L/apis/discovery.k8s.io/v1/watch/namespaces/{namespace}/endpointslices/{name}Ò	©
discovery_v1¥watch changes to an object of kind EndpointSlice. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*'watchDiscoveryV1NamespacedEndpointSlice2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
j]
x-kubernetes-group-version-kind:8group: discovery.k8s.io
kind: EndpointSlice
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ:
86"4pathname of the EndpointSlice"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKá
/apis/networking.k8s.io/ÍÁ

networkingget information of a group*getNetworkingAPIGroup2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJi
N
200G
E
OK?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup

401

UnauthorizedRhttpsó
/apis/networking.k8s.io/v1/˜Ù
networking_v1get available resources*getNetworkingV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttpsÑ"
)/apis/networking.k8s.io/v1/ingressclasses÷!œ
networking_v1*list or watch objects of kind IngressClass*listNetworkingV1IngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJe
J
200C
A
OK;
9
7#/definitions/io.k8s.api.networking.v1.IngressClassList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
"ü
networking_v1create an IngressClass*createNetworkingV1IngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BI
G
Ebodybody *5
3#/definitions/io.k8s.api.networking.v1.IngressClassBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J¸
F
200?
=
OK7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass
K
201D
B
Created7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass
L
202E
C
Accepted7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
*Ω

networking_v1!delete collection of IngressClass*(deleteNetworkingV1CollectionIngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
J 
#/parameters/pretty-tJGM1-ngà+
0/apis/networking.k8s.io/v1/ingressclasses/{name}”*ñ
networking_v1read the specified IngressClass*readNetworkingV1IngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*Ja
F
200?
=
OK7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass

401

UnauthorizedRhttpsj
x-kubernetes-actionget
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
›
networking_v1"replace the specified IngressClass*replaceNetworkingV1IngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BI
G
Ebodybody *5
3#/definitions/io.k8s.api.networking.v1.IngressClassBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÆ
F
200?
=
OK7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass
K
201D
B
Created7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass

401

UnauthorizedRhttpsj
x-kubernetes-actionput
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
*Å
networking_v1delete an IngressClass*deleteNetworkingV1IngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
Bˆ
networking_v1+partially update the specified IngressClass*patchNetworkingV1IngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJÆ
F
200?
=
OK7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass
K
201D
B
Created7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
J9
75"3pathname of the IngressClass"name*stringòJ 
#/parameters/pretty-tJGM1-ngô
$/apis/networking.k8s.io/v1/ingressesâ
networking_v1%list or watch objects of kind Ingress*'listNetworkingV1IngressForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*J`
E
200>
<
OK6
4
2#/definitions/io.k8s.api.networking.v1.IngressList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKì"
;/apis/networking.k8s.io/v1/namespaces/{namespace}/ingresses”!≈
networking_v1%list or watch objects of kind Ingress*!listNetworkingV1NamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJ`
E
200>
<
OK6
4
2#/definitions/io.k8s.api.networking.v1.IngressList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
"Ü
networking_v1create an Ingress*#createNetworkingV1NamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BD
B
@bodybody *0
.#/definitions/io.k8s.api.networking.v1.IngressBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÌ
A
200:
8
OK2
0
.#/definitions/io.k8s.api.networking.v1.Ingress
F
201?
=
Created2
0
.#/definitions/io.k8s.api.networking.v1.Ingress
G
202@
>
Accepted2
0
.#/definitions/io.k8s.api.networking.v1.Ingress

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
*∏

networking_v1delete collection of Ingress*-deleteNetworkingV1CollectionNamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
J#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngà+
B/apis/networking.k8s.io/v1/namespaces/{namespace}/ingresses/{name}¡*å
networking_v1read the specified Ingress*!readNetworkingV1NamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.networking.v1.Ingress

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
…
networking_v1replace the specified Ingress*$replaceNetworkingV1NamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BD
B
@bodybody *0
.#/definitions/io.k8s.api.networking.v1.IngressBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J§
A
200:
8
OK2
0
.#/definitions/io.k8s.api.networking.v1.Ingress
F
201?
=
Created2
0
.#/definitions/io.k8s.api.networking.v1.Ingress

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
*¸
networking_v1delete an Ingress*#deleteNetworkingV1NamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJª
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status
R
202K
I
Accepted=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
BÁ
networking_v1&partially update the specified Ingress*"patchNetworkingV1NamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ§
A
200:
8
OK2
0
.#/definitions/io.k8s.api.networking.v1.Ingress
F
201?
=
Created2
0
.#/definitions/io.k8s.api.networking.v1.Ingress

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
J4
20".pathname of the Ingress"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ng¿#
I/apis/networking.k8s.io/v1/namespaces/{namespace}/ingresses/{name}/statusÚ"ú
networking_v1$read status of the specified Ingress*'readNetworkingV1NamespacedIngressStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J\
A
200:
8
OK2
0
.#/definitions/io.k8s.api.networking.v1.Ingress

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
Ÿ
networking_v1'replace status of the specified Ingress**replaceNetworkingV1NamespacedIngressStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BD
B
@bodybody *0
.#/definitions/io.k8s.api.networking.v1.IngressBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J§
A
200:
8
OK2
0
.#/definitions/io.k8s.api.networking.v1.Ingress
F
201?
=
Created2
0
.#/definitions/io.k8s.api.networking.v1.Ingress

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
B˜
networking_v10partially update status of the specified Ingress*(patchNetworkingV1NamespacedIngressStatus2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ§
A
200:
8
OK2
0
.#/definitions/io.k8s.api.networking.v1.Ingress
F
201?
=
Created2
0
.#/definitions/io.k8s.api.networking.v1.Ingress

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
J4
20".pathname of the Ingress"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngÜ	
//apis/networking.k8s.io/v1/watch/ingressclasses“Î
networking_v1xwatch individual changes to a list of IngressClass. deprecated: use the 'watch' parameter with a list operation instead.*!watchNetworkingV1IngressClassList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK¸	
6/apis/networking.k8s.io/v1/watch/ingressclasses/{name}¡	ü
networking_v1≥watch changes to an object of kind IngressClass. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchNetworkingV1IngressClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
j]
x-kubernetes-group-version-kind:8group: networking.k8s.io
kind: IngressClass
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ9
75"3pathname of the IngressClass"name*stringòJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKÇ	
*/apis/networking.k8s.io/v1/watch/ingresses”Ï
networking_v1swatch individual changes to a list of Ingress. deprecated: use the 'watch' parameter with a list operation instead.*,watchNetworkingV1IngressListForAllNamespaces2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK∏	
A/apis/networking.k8s.io/v1/watch/namespaces/{namespace}/ingressesÚÊ
networking_v1swatch individual changes to a list of Ingress. deprecated: use the 'watch' parameter with a list operation instead.*&watchNetworkingV1NamespacedIngressList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK©

H/apis/networking.k8s.io/v1/watch/namespaces/{namespace}/ingresses/{name}‹	ö
networking_v1Æwatch changes to an object of kind Ingress. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*"watchNetworkingV1NamespacedIngress2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jX
x-kubernetes-group-version-kind53group: networking.k8s.io
kind: Ingress
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ4
20".pathname of the Ingress"name*stringòJ#!
#/parameters/namespace-vgWSWtn3J 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK˛
/apis/storage.k8s.io/‰·
storageget information of a group*getStorageAPIGroup2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJi
N
200G
E
OK?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup

401

UnauthorizedRhttpsé
/apis/storage.k8s.io/v1/ÒÓ

storage_v1get available resources*getStorageV1APIResources2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json:application/yaml:#application/vnd.kubernetes.protobuf:application/cborJp
U
200N
L
OKF
D
B#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList

401

UnauthorizedRhttps÷!
&/apis/storage.k8s.io/v1/storageclasses´!√

storage_v1*list or watch objects of kind StorageClass*listStorageV1StorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*B-+
)#/parameters/allowWatchBookmarks-HC2hJt-JB" 
#/parameters/continue-QfD61s0iB'%
##/parameters/fieldSelector-xIcQKXFGB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCB
#/parameters/watch-XNNPZGbKJb
G
200@
>
OK8
6
4#/definitions/io.k8s.api.storage.v1.StorageClassList

401

UnauthorizedRhttpsj
x-kubernetes-actionlist
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
"â

storage_v1create a StorageClass*createStorageV1StorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BF
D
Bbodybody *2
0#/definitions/io.k8s.api.storage.v1.StorageClassBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†JÛ
C
200<
:
OK4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass
H
201A
?
Created4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass
I
202B
@
Accepted4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass

401

UnauthorizedRhttpsj
x-kubernetes-actionpost
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
*¥


storage_v1!delete collection of StorageClass*%deleteStorageV1CollectionStorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQB" 
#/parameters/continue-QfD61s0iBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B'%
##/parameters/fieldSelector-xIcQKXFGB,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB'%
##/parameters/labelSelector-5Zw57w4CB
#/parameters/limit-1NfNmdNHB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOB)'
%#/parameters/resourceVersion-5WAnf1kxB.,
*#/parameters/resourceVersionMatch-t8XhRHeCB+)
'#/parameters/sendInitialEvents-rLXlEK_kB'%
##/parameters/shardSelector-Kgyki_3_B(&
$#/parameters/timeoutSeconds-yvYezaOCJg
L
200E
C
OK=
;
9#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Status

401

UnauthorizedRhttpsj*
x-kubernetes-actiondeletecollection
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
J 
#/parameters/pretty-tJGM1-ngº*
-/apis/storage.k8s.io/v1/storageclasses/{name}ä*ä

storage_v1read the specified StorageClass*readStorageV1StorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*J^
C
200<
:
OK4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass

401

UnauthorizedRhttpsj
x-kubernetes-actionget
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
À

storage_v1"replace the specified StorageClass*replaceStorageV1StorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*BF
D
Bbodybody *2
0#/definitions/io.k8s.api.storage.v1.StorageClassBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-Qy4HdaTWB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†J®
C
200<
:
OK4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass
H
201A
?
Created4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass

401

UnauthorizedRhttpsj
x-kubernetes-actionput
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
*Â

storage_v1delete a StorageClass*deleteStorageV1StorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:*/*B
#/parameters/body-2Y1dVQaQBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B,*
(#/parameters/gracePeriodSeconds--K5HaBOSBJH
F#/parameters/ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqjB*(
&#/parameters/orphanDependents-uRB25kX5B+)
'#/parameters/propagationPolicy-6jk3prlOJ©
C
200<
:
OK4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass
I
202B
@
Accepted4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass

401

UnauthorizedRhttpsj 
x-kubernetes-action	delete
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
BÁ

storage_v1+partially update the specified StorageClass*patchStorageV1StorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor:application/json-patch+json:application/merge-patch+json:&application/strategic-merge-patch+json:application/apply-patch+yaml:application/apply-patch+cborB
#/parameters/body-78PwaGsrBû
õòïquery¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed"dryRun2string†B&$
"#/parameters/fieldManager-7c6nTn1TB‹
Ÿ÷”query≠fieldValidation instructs the server on how to handle objects in the request (POST/PUT/PATCH) containing unknown or duplicate fields. Valid values are: - Ignore: This will ignore any unknown fields that are silently dropped from the object, and will ignore all but the last duplicate field that the decoder encounters. This is the default behavior prior to v1.23. - Warn: This will send a warning via the standard warning response header for each unknown field that is dropped from the object, and for each duplicate field that is encountered. The request will still succeed if there are no other errors, and will only persist the last of any duplicate fields. This is the default in v1.23+ - Strict: This will fail the request with a BadRequest error if any unknown fields would be dropped from the object, or if any duplicate fields are present. The error returned from the server will contain all unknown and duplicate fields encountered."fieldValidation2string†B
#/parameters/force-tOGGb0YiJ®
C
200<
:
OK4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass
H
201A
?
Created4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass

401

UnauthorizedRhttpsj
x-kubernetes-actionpatch
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
J9
75"3pathname of the StorageClass"name*stringòJ 
#/parameters/pretty-tJGM1-ng˙
,/apis/storage.k8s.io/v1/watch/storageclasses…‚

storage_v1xwatch individual changes to a list of StorageClass. deprecated: use the 'watch' parameter with a list operation instead.*watchStorageV1StorageClassList2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj#
x-kubernetes-action
watchlist
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbK	
3/apis/storage.k8s.io/v1/watch/storageclasses/{name}∏	ñ

storage_v1≥watch changes to an object of kind StorageClass. deprecated: use the 'watch' parameter with a list operation instead, filtered to a single item with the 'fieldSelector' parameter.*watchStorageV1StorageClass2application/json2application/yaml2#application/vnd.kubernetes.protobuf2application/cbor2application/json;stream=watch20application/vnd.kubernetes.protobuf;stream=watch2application/cbor-seq:*/*Jk
P
200I
G
OKA
?
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent

401

UnauthorizedRhttpsj
x-kubernetes-actionwatch
jZ
x-kubernetes-group-version-kind75group: storage.k8s.io
kind: StorageClass
version: v1
J-+
)#/parameters/allowWatchBookmarks-HC2hJt-JJ" 
#/parameters/continue-QfD61s0iJ'%
##/parameters/fieldSelector-xIcQKXFGJ'%
##/parameters/labelSelector-5Zw57w4CJ
#/parameters/limit-1NfNmdNHJ9
75"3pathname of the StorageClass"name*stringòJ 
#/parameters/pretty-tJGM1-ngJ)'
%#/parameters/resourceVersion-5WAnf1kxJ.,
*#/parameters/resourceVersionMatch-t8XhRHeCJ+)
'#/parameters/sendInitialEvents-rLXlEK_kJ'%
##/parameters/shardSelector-Kgyki_3_J(&
$#/parameters/timeoutSeconds-yvYezaOCJ
#/parameters/watch-XNNPZGbKJﬁ≥ 
Ñ
%io.k8s.api.apps.v1.ControllerRevision⁄"±ControllerRevision implements an immutable snapshot of state data. Clients are responsible for serializing and deserializing the objects that contain their internal state. Once a ControllerRevision has been successfully created, it can not be updated. The API Server will fail validation of all requests that attempt to mutate the Data field. ControllerRevisions may, however, be deleted. Note that, due to its use by both the DaemonSet and StatefulSet controllers for update and rollback, this object is beta. However, it may be subject to name and representation changes in future releases, and clients should not depend on its stability. It is primarily for internal use by controllers.ödata≤
object ±
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
y
dataq
:#/definitions/io.k8s.apimachinery.pkg.runtime.RawExtension"3Data is the serialized representation of the state.
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
b
revisionVint64"ARevision indicates the revision of the state represented by Data.≤	
integer˙\
x-kubernetes-group-version-kind97- group: apps
  kind: ControllerRevision
  version: v1

´	
)io.k8s.api.apps.v1.ControllerRevisionList˝"UControllerRevisionList is a resource containing a list of ControllerRevision objects.öitems≤
object ¨
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
w
itemsn"(Items is the list of ControllerRevisions≤
array∫7
5
3#/definitions/io.k8s.api.apps.v1.ControllerRevision
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
≥
metadata¶
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"gMore info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙`
x-kubernetes-group-version-kind=;- group: apps
  kind: ControllerRevisionList
  version: v1

ü
io.k8s.api.apps.v1.DaemonSet˛"7DaemonSet represents the configuration of a daemon set.öspec≤
object Ÿ

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
”
spec 
.#/definitions/io.k8s.api.apps.v1.DaemonSetSpec"óThe desired behavior of this daemon set. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
Æ
status£
0#/definitions/io.k8s.api.apps.v1.DaemonSetStatus"ÓThe current status of this daemon set. This data may be out of date by some window of time. Populated by the system. Read-only. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙S
x-kubernetes-group-version-kind0.- group: apps
  kind: DaemonSet
  version: v1

º
%io.k8s.api.apps.v1.DaemonSetConditioní"IDaemonSetCondition describes the state of a DaemonSet at a certain point.≤
object ∏
ë
lastTransitionTime{
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"@Last time the condition transitioned from one status to another.
Y
messageN"AA human readable message indicating details about the transition.≤
string
F
reason<"/The reason for the condition's last transition.≤
string
L
statusB"5Status of the condition, one of True, False, Unknown.≤
string
1
type)"Type of DaemonSet condition.≤
string
Ó
 io.k8s.api.apps.v1.DaemonSetList…"-DaemonSetList is a collection of daemon sets.öitems≤
object ©
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
\
itemsS"A list of daemon sets.≤
array∫.
,
*#/definitions/io.k8s.api.apps.v1.DaemonSet
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
À
metadataæ
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"Standard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙W
x-kubernetes-group-version-kind42- group: apps
  kind: DaemonSetList
  version: v1

˜
 io.k8s.api.apps.v1.DaemonSetSpec“"3DaemonSetSpec is the specification of a daemon set.öselectorötemplate≤
object ¯

í
minReadySeconds˛int32"ËThe minimum number of seconds for which a newly created DaemonSet pod should be ready without any of its container crashing, for it to be considered available. Defaults to 0 (pod will be considered available as soon as it is ready).≤	
integer
ø
revisionHistoryLimit¶int32"êThe number of old history to retain to allow rollback. This is a pointer to distinguish between explicit zero and not specified. Defaults to 10.≤	
integer
¡
selector¥
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"ÔA label query over pods that are managed by the daemon set. Must match in order to be controlled. It must match the pod template's labels. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/labels/#label-selectors
ƒ
template∑
0#/definitions/io.k8s.api.core.v1.PodTemplateSpec"ÇAn object that describes the pod that will be created. The DaemonSet will create exactly one copy of this pod on every node that matches the template's node selector (or on every node if no node selector is specified). The only allowed template.spec.restartPolicy value is "Always". More info: https://kubernetes.io/docs/concepts/workloads/controllers/replicationcontroller#pod-template
ì
updateStrategyÄ
8#/definitions/io.k8s.api.apps.v1.DaemonSetUpdateStrategy"DAn update strategy to replace existing DaemonSet pods with new pods.
›
"io.k8s.api.apps.v1.DaemonSetStatus∂">DaemonSetStatus represents the current status of a daemon set.öcurrentNumberScheduledönumberMisscheduledödesiredNumberScheduledönumberReady≤
object í
‰
collisionCount—int32"ªCount of hash collisions for the DaemonSet. The DaemonSet controller uses this field as a collision avoidance mechanism when it needs to create the name for the newest ControllerRevision.≤	
integer
¬

conditions≥"LRepresents the latest available observations of a DaemonSet's current state.≤
array∫7
5
3#/definitions/io.k8s.api.apps.v1.DaemonSetCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

„
currentNumberScheduled»int32"≤The number of nodes that are running at least 1 daemon pod and are supposed to run the daemon pod. More info: https://kubernetes.io/docs/concepts/workloads/controllers/daemonset/≤	
integer
Ù
desiredNumberScheduledŸint32"√The total number of nodes that should be running the daemon pod (including nodes correctly running the daemon pod). More info: https://kubernetes.io/docs/concepts/workloads/controllers/daemonset/≤	
integer
 
numberAvailable∂int32"†The number of nodes that should be running the daemon pod and have one or more of the daemon pod running and available (ready for at least spec.minReadySeconds)≤	
integer
›
numberMisscheduled∆int32"∞The number of nodes that are running the daemon pod, but are not supposed to run the daemon pod. More info: https://kubernetes.io/docs/concepts/workloads/controllers/daemonset/≤	
integer
µ
numberReady•int32"ènumberReady is the number of nodes that should be running the daemon pod and have one or more of the daemon pod running with a Ready Condition.≤	
integer
≈
numberUnavailableØint32"ôThe number of nodes that should be running the daemon pod and have none of the daemon pod running and available (ready for at least spec.minReadySeconds)≤	
integer
l
observedGenerationVint64"AThe most recent generation observed by the daemon set controller.≤	
integer
l
updatedNumberScheduledRint32"=The total number of nodes that are running updated daemon pod≤	
integer
û
*io.k8s.api.apps.v1.DaemonSetUpdateStrategyÔ"XDaemonSetUpdateStrategy is a struct used to control the update strategy for a DaemonSet.≤
object Ü
í
rollingUpdateÄ
7#/definitions/io.k8s.api.apps.v1.RollingUpdateDaemonSet"ERolling update config params. Present only if type = "RollingUpdate".
o
typeg"ZType of daemon set update. Can be "RollingUpdate" or "OnDelete". Default is RollingUpdate.≤
string
â

io.k8s.api.apps.v1.DeploymentÁ	"@Deployment enables declarative updates for Pods and ReplicaSets.öspec≤
object ∏
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
s
speck
/#/definitions/io.k8s.api.apps.v1.DeploymentSpec"8Specification of the desired behavior of the Deployment.
o
statuse
1#/definitions/io.k8s.api.apps.v1.DeploymentStatus"0Most recently observed status of the Deployment.˙T
x-kubernetes-group-version-kind1/- group: apps
  kind: Deployment
  version: v1

∏
&io.k8s.api.apps.v1.DeploymentConditionç"KDeploymentCondition describes the state of a deployment at a certain point.≤
object ±
ë
lastTransitionTime{
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"@Last time the condition transitioned from one status to another.
v
lastUpdateTimed
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time")The last time this condition was updated.
Y
messageN"AA human readable message indicating details about the transition.≤
string
F
reason<"/The reason for the condition's last transition.≤
string
L
statusB"5Status of the condition, one of True, False, Unknown.≤
string
2
type*"Type of deployment condition.≤
string
ç
!io.k8s.api.apps.v1.DeploymentListÁ"(DeploymentList is a list of Deployments.öitems≤
object À
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
h
items_"!Items is the list of Deployments.≤
array∫/
-
+#/definitions/io.k8s.api.apps.v1.Deployment
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
b
metadataV
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"Standard list metadata.˙X
x-kubernetes-group-version-kind53- group: apps
  kind: DeploymentList
  version: v1

À
!io.k8s.api.apps.v1.DeploymentSpec•"NDeploymentSpec is the specification of the desired behavior of the Deployment.öselectorötemplate≤
object ∞
É
minReadySecondsÔint32"ŸMinimum number of seconds for which a newly created pod should be ready without any of its container crashing, for it to be considered available. Defaults to 0 (pod will be considered available as soon as it is ready)≤	
integer
@
paused6"(Indicates that the deployment is paused.≤	
boolean
†
progressDeadlineSecondsÑint32"ÓThe maximum time in seconds for a deployment to make progress before it is considered to be failed. The deployment controller will continue to process failed deployments and a condition with a ProgressDeadlineExceeded reason will be surfaced in the deployment status. Note that progress will not be estimated during the time a deployment is paused. Defaults to 600s.≤	
integer
í
replicasÖint32"pNumber of desired pods. This is a pointer to distinguish between explicit zero and not specified. Defaults to 1.≤	
integer
√
revisionHistoryLimit™int32"îThe number of old ReplicaSets to retain to allow rollback. This is a pointer to distinguish between explicit zero and not specified. Defaults to 10.≤	
integer
ˆ
selectorÈ
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"§Label selector for pods. Existing ReplicaSets whose pods are selected by this will be the ones affected by this deployment. It must match the pod template's labels.
π
strategy¨
3#/definitions/io.k8s.api.apps.v1.DeploymentStrategy"FThe deployment strategy to use to replace existing pods with new ones.˙,
x-kubernetes-patch-strategyretainKeys

≤
template•
0#/definitions/io.k8s.api.core.v1.PodTemplateSpec"qTemplate describes the pods that will be created. The only allowed template.spec.restartPolicy value is "Always".
·
#io.k8s.api.apps.v1.DeploymentStatusπ"HDeploymentStatus is the most recently observed status of the Deployment.≤
object ‡
õ
availableReplicasÖint32"pTotal number of available non-terminating pods (ready for at least minReadySeconds) targeted by this deployment.≤	
integer
ﬁ
collisionCountÀint32"µCount of hash collisions for the Deployment. The Deployment controller uses this field as a collision avoidance mechanism when it needs to create the name for the newest ReplicaSet.≤	
integer
ƒ

conditionsµ"MRepresents the latest available observations of a deployment's current state.≤
array∫8
6
4#/definitions/io.k8s.api.apps.v1.DeploymentCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

`
observedGenerationJint64"5The generation observed by the deployment controller.≤	
integer
~
readyReplicasmint32"XTotal number of non-terminating pods targeted by this Deployment with a Ready Condition.≤	
integer
Ñ
replicasxint32"cTotal number of non-terminating pods targeted by this deployment (their labels match the selector).≤	
integer
⁄
terminatingReplicas¬int32"¨Total number of terminating pods targeted by this deployment. Terminating pods have a non-null .metadata.deletionTimestamp and have not yet reached the Failed or Succeeded .status.phase.

This is a beta field and requires enabling DeploymentReplicaSetTerminatingReplicas feature (enabled by default).≤	
integer
¡
unavailableReplicas©int32"ìTotal number of unavailable pods targeted by this deployment. This is the total number of pods that are still required for the deployment to have 100% available capacity. They may either be pods that are running but not yet available or pods that still have not been created.≤	
integer
ç
updatedReplicaszint32"eTotal number of non-terminating pods targeted by this deployment that have the desired template spec.≤	
integer
ì
%io.k8s.api.apps.v1.DeploymentStrategyÈ"HDeploymentStrategy describes how to replace existing pods with new ones.≤
object ê
£
rollingUpdateë
8#/definitions/io.k8s.api.apps.v1.RollingUpdateDeployment"URolling update config params. Present only if DeploymentStrategyType = RollingUpdate.
h
type`"SType of deployment. Can be "Recreate" or "RollingUpdate". Default is RollingUpdate.≤
string
Ù
io.k8s.api.apps.v1.ReplicaSet“"YReplicaSet ensures that a specified number of pod replicas are running at any given time.öspec≤
object ä
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
»
metadataª
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"˘If the Labels of a ReplicaSet are empty, they are defaulted to be the same as the Pod(s) that the ReplicaSet manages. Standard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ı
specÏ
/#/definitions/io.k8s.api.apps.v1.ReplicaSetSpec"∏Spec defines the specification of the desired behavior of the ReplicaSet. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
«
statusº
1#/definitions/io.k8s.api.apps.v1.ReplicaSetStatus"ÜStatus is the most recently observed status of the ReplicaSet. This data may be out of date by some window of time. Populated by the system. Read-only. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙T
x-kubernetes-group-version-kind1/- group: apps
  kind: ReplicaSet
  version: v1

∆
&io.k8s.api.apps.v1.ReplicaSetConditionõ"LReplicaSetCondition describes the state of a replica set at a certain point.≤
object æ
ï
lastTransitionTime
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"DThe last time the condition transitioned from one status to another.
Y
messageN"AA human readable message indicating details about the transition.≤
string
F
reason<"/The reason for the condition's last transition.≤
string
L
statusB"5Status of the condition, one of True, False, Unknown.≤
string
3
type+"Type of replica set condition.≤
string
∆	
!io.k8s.api.apps.v1.ReplicaSetList†	".ReplicaSetList is a collection of ReplicaSets.öitems≤
object ˛
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
¨
items¢"dList of ReplicaSets. More info: https://kubernetes.io/docs/concepts/workloads/controllers/replicaset≤
array∫/
-
+#/definitions/io.k8s.api.apps.v1.ReplicaSet
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙X
x-kubernetes-group-version-kind53- group: apps
  kind: ReplicaSetList
  version: v1

¸	
!io.k8s.api.apps.v1.ReplicaSetSpec÷	"4ReplicaSetSpec is the specification of a ReplicaSet.öselector≤
object Ü	
É
minReadySecondsÔint32"ŸMinimum number of seconds for which a newly created pod should be ready without any of its container crashing, for it to be considered available. Defaults to 0 (pod will be considered available as soon as it is ready)≤	
integer
Ò
replicas‰int32"ŒReplicas is the number of desired pods. This is a pointer to distinguish between explicit zero and unspecified. Defaults to 1. More info: https://kubernetes.io/docs/concepts/workloads/controllers/replicaset≤	
integer
˝
selector
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"´Selector is a label query over pods that should match the replica count. Label keys and values that must match in order to be controlled by this replica set. It must match the pod template's labels. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/labels/#label-selectors
â
template¸
0#/definitions/io.k8s.api.core.v1.PodTemplateSpec"«Template is the object that describes the pod that will be created if insufficient replicas are detected. More info: https://kubernetes.io/docs/concepts/workloads/controllers/replicaset/#pod-template
ç
#io.k8s.api.apps.v1.ReplicaSetStatusÂ"?ReplicaSetStatus represents the current status of a ReplicaSet.öreplicas≤
object ä
ë
availableReplicas|int32"gThe number of available non-terminating pods (ready for at least minReadySeconds) for this replica set.≤	
integer
≈

conditions∂"NRepresents the latest available observations of a replica set's current state.≤
array∫8
6
4#/definitions/io.k8s.api.apps.v1.ReplicaSetCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

ú
fullyLabeledReplicasÉint32"nThe number of non-terminating pods that have labels matching the labels of the pod template of the replicaset.≤	
integer

observedGenerationiint64"TObservedGeneration reflects the generation of the most recently observed ReplicaSet.≤	
integer
|
readyReplicaskint32"VThe number of non-terminating pods targeted by this ReplicaSet with a Ready Condition.≤	
integer
π
replicas¨int32"ñReplicas is the most recently observed number of non-terminating pods. More info: https://kubernetes.io/docs/concepts/workloads/controllers/replicaset≤	
integer
—
terminatingReplicasπint32"£The number of terminating pods for this replica set. Terminating pods have a non-null .metadata.deletionTimestamp and have not yet reached the Failed or Succeeded .status.phase.

This is a beta field and requires enabling DeploymentReplicaSetTerminatingReplicas feature (enabled by default).≤	
integer
∞
)io.k8s.api.apps.v1.RollingUpdateDaemonSetÇ"BSpec to control the desired behavior of daemon set rolling update.≤
object Ø
Ü

maxSurge˘	
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"∑	The maximum number of nodes with an existing available DaemonSet pod that can have an updated DaemonSet pod during during an update. Value can be an absolute number (ex: 5) or a percentage of desired pods (ex: 10%). This can not be 0 if MaxUnavailable is 0. Absolute number is calculated from percentage by rounding up to a minimum of 1. Default value is 0. Example: when this is set to 30%, at most 30% of the total number of nodes that should be running the daemon pod (i.e. status.desiredNumberScheduled) can have their a new pod created before the old pod is marked as deleted. The update starts by launching new pods on 30% of nodes. Once an updated pod is available (Ready for at least minReadySeconds) the old DaemonSet pod on that node is marked deleted. If the old pod becomes unavailable for any reason (Ready transitions to false, is evicted, or is drained) an updated pod is immediately created on that node without considering surge limits. Allowing surge implies the possibility that the resources consumed by the daemonset on any given node can double if the readiness check fails, and so resource intensive daemonsets should take into account that they may cause evictions during disruption.
£
maxUnavailableê
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"ŒThe maximum number of DaemonSet pods that can be unavailable during the update. Value can be an absolute number (ex: 5) or a percentage of total number of DaemonSet pods at the start of the update (ex: 10%). Absolute number is calculated from percentage by rounding up. This cannot be 0 if MaxSurge is 0 Default value is 1. Example: when this is set to 30%, at most 30% of the total number of nodes that should be running the daemon pod (i.e. status.desiredNumberScheduled) can have their pods stopped for an update at any given time. The update starts by stopping at most 30% of those DaemonSet pods and then brings up new DaemonSet pods in their place. Once the new pods are available, it then proceeds onto other DaemonSet pods, thus ensuring that at least 70% of original number of DaemonSet pods are available at all times during the update.
Ø
*io.k8s.api.apps.v1.RollingUpdateDeploymentÄ"7Spec to control the desired behavior of rolling update.≤
object ∏
Â
maxSurgeÿ
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"ñThe maximum number of pods that can be scheduled above the desired number of pods. Value can be an absolute number (ex: 5) or a percentage of desired pods (ex: 10%). This can not be 0 if MaxUnavailable is 0. Absolute number is calculated from percentage by rounding up. Defaults to 25%. Example: when this is set to 30%, the new ReplicaSet can be scaled up immediately when the rolling update starts, such that the total number of old and new pods do not exceed 130% of desired pods. Once old pods have been killed, new ReplicaSet can be scaled up further, ensuring that total number of pods running at any time during the update is at most 130% of desired pods.
Õ
maxUnavailable∫
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"¯The maximum number of pods that can be unavailable during the update. Value can be an absolute number (ex: 5) or a percentage of desired pods (ex: 10%). Absolute number is calculated from percentage by rounding down. This can not be 0 if MaxSurge is 0. Defaults to 25%. Example: when this is set to 30%, the old ReplicaSet can be scaled down to 70% of desired pods immediately when the rolling update starts. Once new pods are ready, old ReplicaSet can be scaled down further, followed by scaling up the new ReplicaSet, ensuring that the total number of pods available at all times during the update is at least 70% of desired pods.
·	
3io.k8s.api.apps.v1.RollingUpdateStatefulSetStrategy©	"kRollingUpdateStatefulSetStrategy is used to communicate parameter for RollingUpdateStatefulSetStrategyType.≤
object ≠
ƒ
maxUnavailable±
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"ÔThe maximum number of pods that can be unavailable during the update. Value can be an absolute number (ex: 5) or a percentage of desired pods (ex: 10%). Absolute number is calculated from percentage by rounding up. This can not be 0. Defaults to 1. This field is beta-level and is enabled by default. The field applies to all pods in the range 0 to Replicas-1. That means if there is any unavailable pod in the range 0 to Replicas-1, it will be counted towards MaxUnavailable. This setting might not be effective for the OrderedReady podManagementPolicy. That policy ensures pods are created and become ready one at a time.
„
	partition’int32"øPartition indicates the ordinal at which the StatefulSet should be partitioned for updates. During a rolling update, all pods from ordinal Replicas-1 to Partition are updated. All pods from ordinal Partition-1 to 0 remain untouched. This is helpful in being able to do a canary based deployment. The default value is 0.≤	
integer
∞
io.k8s.api.apps.v1.StatefulSetç"¢StatefulSet represents a set of pods with consistent identities. Identities are defined as:
  - Network: A single stable DNS and hostname.
  - Storage: As many VolumeClaims as requested.

The StatefulSet guarantees that a given network identity will always map to the same storage identity.öspec≤
object ˙
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
t
specl
0#/definitions/io.k8s.api.apps.v1.StatefulSetSpec"8Spec defines the desired identities of pods in this set.
Ø
status§
2#/definitions/io.k8s.api.apps.v1.StatefulSetStatus"nStatus is the current status of Pods in this StatefulSet. This data may be out of date by some window of time.˙U
x-kubernetes-group-version-kind20- group: apps
  kind: StatefulSet
  version: v1

ƒ
'io.k8s.api.apps.v1.StatefulSetConditionò"MStatefulSetCondition describes the state of a statefulset at a certain point.≤
object ∫
ë
lastTransitionTime{
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"@Last time the condition transitioned from one status to another.
Y
messageN"AA human readable message indicating details about the transition.≤
string
F
reason<"/The reason for the condition's last transition.≤
string
L
statusB"5Status of the condition, one of True, False, Unknown.≤
string
3
type+"Type of statefulset condition.≤
string
á	
"io.k8s.api.apps.v1.StatefulSetList‡"0StatefulSetList is a collection of StatefulSets.öitems≤
object ª
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
k
itemsb"#Items is the list of stateful sets.≤
array∫0
.
,#/definitions/io.k8s.api.apps.v1.StatefulSet
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
Œ
metadata¡
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÅStandard list's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙Y
x-kubernetes-group-version-kind64- group: apps
  kind: StatefulSetList
  version: v1

Ä
&io.k8s.api.apps.v1.StatefulSetOrdinals’"aStatefulSetOrdinals describes the policy used for replica ordinal assignment in this StatefulSet.≤
object „
‡
start÷int32"¿start is the number representing the first replica's index. It may be used to number replicas from an alternate index (eg: 1-indexed) over the default 0-indexed names, or to orchestrate progressive movement of replicas from one StatefulSet to another. If set, replica indices will be in the range:
  [.spec.ordinals.start, .spec.ordinals.start + .spec.replicas).
If unset, defaults to 0. Replica indices will be in the range:
  [0, .spec.replicas).≤	
integer
ÿ
Bio.k8s.api.apps.v1.StatefulSetPersistentVolumeClaimRetentionPolicyë"ÖStatefulSetPersistentVolumeClaimRetentionPolicy describes the policy used for PVCs created from the StatefulSet VolumeClaimTemplates.≤
object ˙
£
whenDeletedì"ÖWhenDeleted specifies what happens to PVCs created from StatefulSet VolumeClaimTemplates when the StatefulSet is deleted. The default policy of `Retain` causes PVCs to not be affected by StatefulSet deletion. The `Delete` policy causes those PVCs to be deleted.≤
string
—

whenScaled¬"¥WhenScaled specifies what happens to PVCs created from StatefulSet VolumeClaimTemplates when the StatefulSet is scaled down. The default policy of `Retain` causes PVCs to not be affected by a scaledown. The `Delete` policy causes the associated PVCs for any excess pods above the replica count to be deleted.≤
string
ı!
"io.k8s.api.apps.v1.StatefulSetSpecŒ!"8A StatefulSetSpec is the specification of a StatefulSet.öselectorötemplate≤
object Ô 
Ç
minReadySecondsÓint32"ÿMinimum number of seconds for which a newly created pod should be ready without any of its container crashing for it to be considered available. Defaults to 0 (pod will be considered available as soon as it is ready)≤	
integer
ò
ordinalsã
4#/definitions/io.k8s.api.apps.v1.StatefulSetOrdinals"“ordinals controls the numbering of replica indices in a StatefulSet. The default ordinals behavior assigns a "0" index to the first replica and increments the index by one for each additional replica requested.
Ñ
$persistentVolumeClaimRetentionPolicy€
P#/definitions/io.k8s.api.apps.v1.StatefulSetPersistentVolumeClaimRetentionPolicy"ÜpersistentVolumeClaimRetentionPolicy describes the lifecycle of persistent volume claims created from volumeClaimTemplates. By default, all persistent volume claims are created as needed and retained until manually deleted. This policy allows the lifecycle to be altered, for example by deleting persistent volume claims when their stateful set is deleted, or when their pod is scaled down.
π
podManagementPolicy°"ìpodManagementPolicy controls how pods are created during initial scale up, when replacing pods on nodes, or when scaling down. The default policy is `OrderedReady`, where pods are created in increasing order (pod-0, then pod-1, etc) and the controller will wait until each pod is ready before continuing. When scaling down, the pods are removed in the opposite order. The alternative policy is `Parallel` which will create pods in parallel to match the desired scale without waiting, and on scale down will delete all pods at once.≤
string
è
replicasÇint32"Ïreplicas is the desired number of replicas of the given Template. These are replicas in the sense that they are instantiations of the same Template, but individual replicas also have a consistent identity. If unspecified, defaults to 1.≤	
integer
≠
revisionHistoryLimitîint32"˛revisionHistoryLimit is the maximum number of revisions that will be maintained in the StatefulSet's revision history. The revision history consists of all revisions not represented by a currently applied StatefulSetSpec version. The default value is 10.≤	
integer
®
selectorõ
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"÷selector is a label query over pods that should match the replica count. It must match the pod template's labels. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/labels/#label-selectors
˚
serviceNameÎ"›serviceName is the name of the service that governs this StatefulSet. This service must exist before the StatefulSet, and is responsible for the network identity of the set. Pods get DNS/hostnames that follow the pattern: pod-specific-string.serviceName.default.svc.cluster.local where "pod-specific-string" is managed by the StatefulSet controller.≤
string
è
templateÇ
0#/definitions/io.k8s.api.core.v1.PodTemplateSpec"Õtemplate is the object that describes the pod that will be created if insufficient replicas are detected. Each pod stamped out by the StatefulSet will fulfill this Template, but have a unique identity from the rest of the StatefulSet. Each pod will be named with the format <statefulsetname>-<podindex>. For example, a pod in a StatefulSet named "web" with index number "3" would be named "web-3". The only allowed template.spec.restartPolicy value is "Always".
Â
updateStrategy“
:#/definitions/io.k8s.api.apps.v1.StatefulSetUpdateStrategy"ìupdateStrategy indicates the StatefulSetUpdateStrategy that will be employed to update Pods in the StatefulSet when a revision is made to Template.
§
volumeClaimTemplatesã"õvolumeClaimTemplates is a list of claims that pods are allowed to reference. The StatefulSet controller is responsible for mapping network identities to claims in a way that maintains the identity of a pod. Every claim in this list must have at least one matching (by name) volumeMount in one container in the template. A claim in this list takes precedence over any volumes in the template, with the same name.≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim˙#
x-kubernetes-list-type	atomic

‰
$io.k8s.api.apps.v1.StatefulSetStatusª"@StatefulSetStatus represents the current state of a StatefulSet.öreplicas≤
object ﬂ
ã
availableReplicasvint32"aTotal number of available pods (ready for at least minReadySeconds) targeted by this statefulset.≤	
integer
˛
collisionCountÎint32"’collisionCount is the count of hash collisions for the StatefulSet. The StatefulSet controller uses this field as a collision avoidance mechanism when it needs to create the name for the newest ControllerRevision.≤	
integer
∆

conditions∑"NRepresents the latest available observations of a statefulset's current state.≤
array∫9
7
5#/definitions/io.k8s.api.apps.v1.StatefulSetCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

∞
currentReplicasúint32"ÜcurrentReplicas is the number of Pods created by the StatefulSet controller from the StatefulSet version indicated by currentRevision.≤	
integer
§
currentRevisionê"ÇcurrentRevision, if not empty, indicates the version of the StatefulSet used to generate Pods in the sequence [0,currentReplicas).≤
string
‹
observedGeneration≈int64"ØobservedGeneration is the most recent generation observed for this StatefulSet. It corresponds to the StatefulSet's generation, which is updated on mutation by the API Server.≤	
integer
~
readyReplicasmint32"XreadyReplicas is the number of pods created for this StatefulSet with a Ready Condition.≤	
integer
f
replicasZint32"Ereplicas is the number of Pods created by the StatefulSet controller.≤	
integer
±
updateRevisionû"êupdateRevision, if not empty, indicates the version of the StatefulSet used to generate Pods in the sequence [replicas-updatedReplicas,replicas)≤
string
Ø
updatedReplicasõint32"ÖupdatedReplicas is the number of Pods created by the StatefulSet controller from the StatefulSet version indicated by updateRevision.≤	
integer
∏
,io.k8s.api.apps.v1.StatefulSetUpdateStrategyá"œStatefulSetUpdateStrategy indicates the strategy that the StatefulSet controller will use to perform updates. It includes any additional parameters necessary to perform the update for the indicated strategy.≤
object ¶
π
rollingUpdateß
A#/definitions/io.k8s.api.apps.v1.RollingUpdateStatefulSetStrategy"bRollingUpdate is used to communicate parameters when Type is RollingUpdateStatefulSetStrategyType.
h
type`"SType indicates the type of the StatefulSetUpdateStrategy. Default is RollingUpdate.≤
string
Ã
1io.k8s.api.authentication.v1.BoundObjectReferenceñ"JBoundObjectReference is a reference to an object that a token is bound to.≤
object ª
E

apiVersion7"*apiVersion is API version of the referent.≤
string
õ
kindí"Ñkind of the referent. Valid kinds are 'Pod', 'Secret', 'Node', 'ValidatingWebhookConfiguration', and 'MutatingWebhookConfiguration'.≤
string
*
name""name of the referent.≤
string
(
uid!"uid of the referent.≤
string
Ï

)io.k8s.api.authentication.v1.TokenRequestæ
":TokenRequest requests a token for a given service account.≤
object â	
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
‚
metadata’
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ìmetadata is the standard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata

specw
;#/definitions/io.k8s.api.authentication.v1.TokenRequestSpec"8spec holds information about the request being evaluated
£
statusò
=#/definitions/io.k8s.api.authentication.v1.TokenRequestStatus"Wstatus is filled in by the server and indicates whether the token can be authenticated.˙g
x-kubernetes-group-version-kindDB- group: authentication.k8s.io
  kind: TokenRequest
  version: v1

„
-io.k8s.api.authentication.v1.TokenRequestSpec±"HTokenRequestSpec contains client provided parameters of a token request.≤
object ÿ
â
attestations¯"Àattestations is a map of well-known keys to string-slice values. The values for each key have a specific semantic meaning, which is documented on the key definition. Requesters of tokens may ask the Kubernetes API Server to attest to certain claims. The API Server may perform authorization checks depending on the key of this map.™
≤
array∫
≤
string≤
object
∫
	audiences¨"Èaudiences are the intendend audiences of the token. A recipient of a token must identify themself with an identifier in the list of audiences of the token, and otherwise should reject the token. A token issued for multiple audiences may be used to authenticate against any of the audiences listed but implies a high degree of trust between the target audiences.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

é
boundObjectRef˚
?#/definitions/io.k8s.api.authentication.v1.BoundObjectReference"∑boundObjectRef is a reference to an object that the token will be bound to. The token will only be valid for as long as the bound object exists. NOTE: The API server's TokenReview endpoint will validate the BoundObjectRef, but other audiences may not. Keep ExpirationSeconds small if you want prompt revocation.
˚
expirationSecondsÂint64"œexpirationSeconds is the requested duration of validity of the request. The token issuer may return a token with a different validity duration so a client needs to check the 'expiration' field in a response.≤	
integer
À
/io.k8s.api.authentication.v1.TokenRequestStatusó"4TokenRequestStatus is the result of a token request.≤
object “
ñ
expirationTimestamp
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"DexpirationTimestamp is the time of expiration of the returned token.
7
token."!token is the opaque bearer token.≤
string
ó
3io.k8s.api.authorization.v1.FieldSelectorAttributesﬂ"ìFieldSelectorAttributes indicates a field limited access. Webhook authors are encouraged to * ensure rawSelector and requirements are not both set * consider the requirements field if set * not try to parse or consider the rawSelector field if set. This is to avoid another CVE-2022-2880 (i.e. getting different systems to agree on how exactly to parse a query is not something we want), see https://www.oxeye.io/resources/golang-parameter-smuggling-attack for more details. For the *SubjectAccessReview endpoints of the kube-apiserver: * If rawSelector is empty and requirements are empty, the request is not limited. * If rawSelector is present and requirements are empty, the rawSelector will be parsed and limited if the parsing succeeds. * If rawSelector is empty and requirements are present, the requirements should be honored * If rawSelector is present and requirements are present, the request is invalid.≤
object ∫
Ø
rawSelectorü"ërawSelector is the serialization of a field selector that would be included in a query parameter. Webhook implementations are encouraged to ignore rawSelector. The kube-apiserver's *SubjectAccessReview will parse the rawSelector as long as the requirements are not present.≤
string
Ö
requirementsÙ"Ôrequirements is the parsed interpretation of a field selector. All requirements must be met for a resource instance to match the selector. Webhook implementations should handle requirements, but how to handle them is up to the webhook. Since requirements can only limit the request, it is safe to authorize as unlimited request if the requirements are not understood.≤
array∫O
M
K#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.FieldSelectorRequirement˙#
x-kubernetes-list-type	atomic

ó
3io.k8s.api.authorization.v1.LabelSelectorAttributesﬂ"ìLabelSelectorAttributes indicates a label limited access. Webhook authors are encouraged to * ensure rawSelector and requirements are not both set * consider the requirements field if set * not try to parse or consider the rawSelector field if set. This is to avoid another CVE-2022-2880 (i.e. getting different systems to agree on how exactly to parse a query is not something we want), see https://www.oxeye.io/resources/golang-parameter-smuggling-attack for more details. For the *SubjectAccessReview endpoints of the kube-apiserver: * If rawSelector is empty and requirements are empty, the request is not limited. * If rawSelector is present and requirements are empty, the rawSelector will be parsed and limited if the parsing succeeds. * If rawSelector is empty and requirements are present, the requirements should be honored * If rawSelector is present and requirements are present, the request is invalid.≤
object ∫
Ø
rawSelectorü"ërawSelector is the serialization of a field selector that would be included in a query parameter. Webhook implementations are encouraged to ignore rawSelector. The kube-apiserver's *SubjectAccessReview will parse the rawSelector as long as the requirements are not present.≤
string
Ö
requirementsÙ"Ôrequirements is the parsed interpretation of a label selector. All requirements must be met for a resource instance to match the selector. Webhook implementations should handle requirements, but how to handle them is up to the webhook. Since requirements can only limit the request, it is safe to authorize as unlimited request if the requirements are not understood.≤
array∫O
M
K#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelectorRequirement˙#
x-kubernetes-list-type	atomic

∞
1io.k8s.api.authorization.v1.NonResourceAttributes˙"{NonResourceAttributes includes the authorization attributes available for non-resource requests to the Authorizer interface≤
object o
8
path0"#path is the URL path of the request≤
string
3
verb+"verb is the standard HTTP verb≤
string
—
+io.k8s.api.authorization.v1.NonResourceRule°"LNonResourceRule holds information that describes a rule for the non-resourceöverbs≤
object º
Ò
nonResourceURLs›"önonResourceURLs is a set of partial urls that a user should have access to.  *s are allowed, but only as the full, final step in the path.  "*" means all.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

≈
verbsª"yverbs is a list of kubernetes non-resource API verbs, like: get, post, put, delete, patch, head, options.  "*" means all.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

£
.io.k8s.api.authorization.v1.ResourceAttributes"tResourceAttributes includes the authorization attributes available for resource requests to the Authorizer interface≤
object Î

¬
fieldSelector∞
A#/definitions/io.k8s.api.authorization.v1.FieldSelectorAttributes"kfieldSelector describes the limitation on access based on field.  It can only limit access, not broaden it.
M
groupD"7group is the API Group of the Resource.  "*" means all.≤
string
√
labelSelector±
A#/definitions/io.k8s.api.authorization.v1.LabelSelectorAttributes"llabelSelector describes the limitation on access based on labels.  It can only limit access, not broaden it.
Ç
namez"mname is the name of the resource being requested for a "get" or deleted for a "delete". "" (empty) means all.≤
string
Ù
	namespaceÊ"ÿnamespace is the namespace of the action being requested.  Currently, there is no distinction between no namespace and all namespaces "" (empty) is defaulted for LocalSubjectAccessReviews "" (empty) is empty for cluster-scoped resources "" (empty) means "all" for namespace scoped resources from a SubjectAccessReview or SelfSubjectAccessReview≤
string
X
resourceL"?resource is one of the existing resource types.  "*" means all.≤
string
^
subresourceO"Bsubresource is one of the existing resource types.  "" means none.≤
string
É
verb{"nverb is a kubernetes resource API verb, like: get, list, watch, create, update, delete, proxy.  "*" means all.≤
string
S
versionH";version is the API Version of the Resource.  "*" means all.≤
string
’	
(io.k8s.api.authorization.v1.ResourceRule®	"¨ResourceRule is the list of actions the subject is allowed to perform on resources. The list ordering isn't significant, may contain duplicates, and possibly be incomplete.överbs≤
object ‚
©
	apiGroupsõ"ÿapiGroups is the name of the APIGroup that contains the resources.  If multiple API groups are specified, any action requested against one of the enumerated resources in any API group will be allowed.  "*" means all.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ﬂ
resourceNamesÕ"äresourceNames is an optional white list of names that the rule applies to.  An empty set means that everything is allowed.  "*" means all.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ä
	resources¸"πresources is a list of resources this rule applies to.  "*" means all in the specified apiGroups.
 "*/foo" represents the subresource 'foo' for all resources in the specified apiGroups.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ƒ
verbs∫"xverbs is a list of kubernetes resource API verbs, like: get, list, watch, create, update, delete, proxy.  "*" means all.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic


3io.k8s.api.authorization.v1.SelfSubjectAccessReview∏"ˆSelfSubjectAccessReview checks whether or the current user can perform an action.  Not filling in a spec.namespace means "in all namespaces".  Self is a special case, because users should always be able to check whether they can perform an actionöspec≤
object µ	
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
ﬁ
metadata—
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"èmetadata is the standard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
™
spec°
E#/definitions/io.k8s.api.authorization.v1.SelfSubjectAccessReviewSpec"Xspec holds information about the request being evaluated.  user and groups must be empty
ß
statusú
C#/definitions/io.k8s.api.authorization.v1.SubjectAccessReviewStatus"Ustatus is filled in by the server and indicates whether the request is allowed or not˙q
x-kubernetes-group-version-kindNL- group: authorization.k8s.io
  kind: SelfSubjectAccessReview
  version: v1

ß
7io.k8s.api.authorization.v1.SelfSubjectAccessReviewSpecÎ"åSelfSubjectAccessReviewSpec is a description of the access request.  Exactly one of resourceAttributes and nonResourceAttributes must be set≤
object Õ
™
nonResourceAttributesê
?#/definitions/io.k8s.api.authorization.v1.NonResourceAttributes"MnonResourceAttributes describes information for a non-resource access request
ù
resourceAttributesÜ
<#/definitions/io.k8s.api.authorization.v1.ResourceAttributes"FresourceAttributes describes information for a resource access request
‡
2io.k8s.api.authorization.v1.SelfSubjectRulesReview©"àSelfSubjectRulesReview enumerates the set of actions the current user can perform within a namespace. The returned list of actions may be incomplete depending on the server's authorization mode, and any errors experienced during the evaluation. SelfSubjectRulesReview should be used by UIs to show/hide actions, or to quickly let an end user reason about their permissions. It should NOT Be used by external systems to drive authorization decisions as this raises confused deputy, cache lifetime/revocation, and correctness concerns. SubjectAccessReview, and LocalAccessReview are the correct way to defer authorization decisions to the API server.öspec≤
object ï	
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
ﬁ
metadata—
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"èmetadata is the standard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ä
specÅ
D#/definitions/io.k8s.api.authorization.v1.SelfSubjectRulesReviewSpec"9spec holds information about the request being evaluated.
ß
statusú
B#/definitions/io.k8s.api.authorization.v1.SubjectRulesReviewStatus"Vstatus is filled in by the server and indicates the set of actions a user can perform.˙p
x-kubernetes-group-version-kindMK- group: authorization.k8s.io
  kind: SelfSubjectRulesReview
  version: v1

·
6io.k8s.api.authorization.v1.SelfSubjectRulesReviewSpec¶"PSelfSubjectRulesReviewSpec defines the specification for SelfSubjectRulesReview.≤
object F
D
	namespace7"*namespace to evaluate rules for. Required.≤
string
ò
5io.k8s.api.authorization.v1.SubjectAccessReviewStatusﬁ"SubjectAccessReviewStatusöallowed≤
object ™
c
allowedX"Jallowed is required. True if the action would be allowed, false otherwise.≤	
boolean
Ç
denied˜"Ëdenied is optional. True if the action would be denied, otherwise false. If both allowed is false and denied is false, then the authorizer has no opinion on whether to authorize the action. Denied may not be true if Allowed is true.≤	
boolean
ﬁ
evaluationError "ºevaluationError is an indication that some error occurred during the authorization check. It is entirely possible to get an error and be able to continue determine authorization status in spite of it. For instance, RBAC can be missing a role, but enough roles are still present and bound to reason about the request.≤
string
]
reasonS"Freason is optional.  It indicates why a request was allowed or denied.≤
string
¬
4io.k8s.api.authorization.v1.SubjectRulesReviewStatusâ"ÁSubjectRulesReviewStatus contains the result of a rules check. This check can be incomplete depending on the set of authorizers the server is configured with and any errors experienced during evaluation. Because authorization rules are additive, if a rule appears in a list it's safe to assume the subject has that permission, even if that list is incomplete.öresourceRulesönonResourceRulesö
incomplete≤
object ‡
å
evaluationError¯"ÍevaluationError can appear in combination with Rules. It indicates an error occurred during rule evaluation, such as an authorizer that doesn't support rule evaluation, and that ResourceRules and/or NonResourceRules may be incomplete.≤
string
›

incompleteŒ"øincomplete is true when the rules returned by this call are incomplete. This is most commonly encountered when an authorizer, such as an external authorizer, doesn't support rules evaluation.≤	
boolean
º
nonResourceRulesß"¥nonResourceRules is the list of actions the subject is allowed to perform on non-resources. The list ordering isn't significant, may contain duplicates, and possibly be incomplete.≤
array∫=
;
9#/definitions/io.k8s.api.authorization.v1.NonResourceRule˙#
x-kubernetes-list-type	atomic

Ø
resourceRulesù"≠resourceRules is the list of actions the subject is allowed to perform on resources. The list ordering isn't significant, may contain duplicates, and possibly be incomplete.≤
array∫:
8
6#/definitions/io.k8s.api.authorization.v1.ResourceRule˙#
x-kubernetes-list-type	atomic

Â
io.k8s.api.autoscaling.v1.Scale¡"2Scale represents a scaling request for a resource.≤
object •

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
·
metadata‘
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ímetadata is the standard object metadata; More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata.
÷
specÕ
1#/definitions/io.k8s.api.autoscaling.v1.ScaleSpec"óspec defines the behavior of the scale. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status.
Ë
status›
3#/definitions/io.k8s.api.autoscaling.v1.ScaleStatus"•status is the current status of the scale. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status. Read-only.˙V
x-kubernetes-group-version-kind31- group: autoscaling
  kind: Scale
  version: v1

◊
#io.k8s.api.autoscaling.v1.ScaleSpecØ":ScaleSpec describes the attributes of a scale subresource.≤
object e
c
replicasWint32"Breplicas is the desired number of instances for the scaled object.≤	
integer
Á
%io.k8s.api.autoscaling.v1.ScaleStatusΩ"AScaleStatus represents the current status of a scale subresource.öreplicas≤
object ‡
j
replicas^int32"Ireplicas is the actual number of observed instances of the scaled object.≤	
integer
Ò
selector‰"÷selector is the label query over pods that should match the replicas count. This is same as the label selector but in the string format to avoid introspection by clients. The string will be in the same format as the query-param syntax. More info about label selectors: https://kubernetes.io/docs/concepts/overview/working-with-objects/labels/≤
string
‡
io.k8s.api.batch.v1.CronJob¿":CronJob represents the configuration of a single cron job.öspec≤
object ô

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ˆ
specÌ
-#/definitions/io.k8s.api.batch.v1.CronJobSpec"ªSpecification of the desired behavior of a cron job, including the schedule. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
À
status¿
/#/definitions/io.k8s.api.batch.v1.CronJobStatus"åCurrent status of a cron job. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙R
x-kubernetes-group-version-kind/-- group: batch
  kind: CronJob
  version: v1

Ô
io.k8s.api.batch.v1.CronJobListÀ")CronJobList is a collection of cron jobs.öitems≤
object ∞
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
c
itemsZ"items is the list of CronJobs.≤
array∫-
+
)#/definitions/io.k8s.api.batch.v1.CronJob
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
À
metadataæ
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"Standard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙V
x-kubernetes-group-version-kind31- group: batch
  kind: CronJobList
  version: v1

ÿ
io.k8s.api.batch.v1.CronJobSpec¥"YCronJobSpec describes how the job execution will look like and when it will actually run.öscheduleöjobTemplate≤
object ±
Õ
concurrencyPolicy∑"©Specifies how to treat concurrent executions of a Job. Valid values are:

- "Allow" (default): allows CronJobs to run concurrently; - "Forbid": forbids concurrent runs, skipping next run if previous run hasn't finished yet; - "Replace": cancels currently running job and replaces it with a new one≤
string
è
failedJobsHistoryLimituint32"`The number of failed finished jobs to retain. Value must be non-negative integer. Defaults to 1.≤	
integer
Ñ
jobTemplateu
1#/definitions/io.k8s.api.batch.v1.JobTemplateSpec"@Specifies the job that will be created when executing a CronJob.
]
scheduleQ"DThe schedule in Cron format, see https://en.wikipedia.org/wiki/Cron.≤
string
«
startingDeadlineSeconds´int64"ïOptional deadline in seconds for starting the job if it misses scheduled time for any reason.  Missed jobs executions will be counted as failed ones.≤	
integer
ó
successfulJobsHistoryLimityint32"dThe number of successful finished jobs to retain. Value must be non-negative integer. Defaults to 3.≤	
integer
†
suspendî"ÖThis flag tells the controller to suspend subsequent executions, it does not apply to already started executions.  Defaults to false.≤	
boolean
ﬂ
timeZone“"ƒThe time zone name for the given schedule, see https://en.wikipedia.org/wiki/List_of_tz_database_time_zones. If not specified, this will default to the time zone of the kube-controller-manager process. The set of valid time zone names and the time zone offset is loaded from the system-wide time zone database by the API server during CronJob validation and the controller manager during execution. If no system-wide time zone database can be found a bundled version of the database is used instead. If the time zone name becomes invalid during the lifetime of a CronJob or due to a change in host configuration, the controller will stop creating new new Jobs and will create a system event with the reason UnknownTimeZone. More information can be found in https://kubernetes.io/docs/concepts/workloads/controllers/cron-jobs/#time-zones≤
string
√
!io.k8s.api.batch.v1.CronJobStatusù"9CronJobStatus represents the current state of a cron job.≤
object ”
°
activeñ"-A list of pointers to currently running jobs.≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.ObjectReference˙#
x-kubernetes-list-type	atomic

ñ
lastScheduleTimeÅ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"FInformation when was the last time the job was successfully scheduled.
ì
lastSuccessfulTime}
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"BInformation when was the last time the job successfully completed.
û
io.k8s.api.batch.v1.JobÇ"1Job represents the configuration of a single job.≤
object Ô	
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
’
specÃ
)#/definitions/io.k8s.api.batch.v1.JobSpec"ûSpecification of the desired behavior of a job. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
¬
status∑
+#/definitions/io.k8s.api.batch.v1.JobStatus"áCurrent status of a job. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙N
x-kubernetes-group-version-kind+)- group: batch
  kind: Job
  version: v1

™
 io.k8s.api.batch.v1.JobConditionÖ".JobCondition describes current state of a job.ötypeöstatus≤
object ∂
p
lastProbeTime_
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"$Last time the condition was checked.
å
lastTransitionTimev
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time";Last time the condition transit from one status to another.
X
messageM"@Human readable message indicating details about last transition.≤
string
J
reason@"3(brief) reason for the condition's last transition.≤
string
L
statusB"5Status of the condition, one of True, False, Unknown.≤
string
?
type7"*Type of job condition, Complete or Failed.≤
string
÷
io.k8s.api.batch.v1.JobList∂" JobList is a collection of jobs.öitems≤
object ®
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
[
itemsR"items is the list of Jobs.≤
array∫)
'
%#/definitions/io.k8s.api.batch.v1.Job
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
À
metadataæ
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"Standard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙R
x-kubernetes-group-version-kind/-- group: batch
  kind: JobList
  version: v1

Â
.io.k8s.api.batch.v1.JobSchedulingConfiguration≤"[JobSchedulingConfiguration composes the reusable workload-aware scheduling building blocks.≤
object ∆
≤
disruptionModeü
K#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupDisruptionMode"œDisruptionMode defines the mode in which the Job's pods can be disrupted. One of Single, All. This field is immutable after creation: it may not be added or removed, and the selected mode may not be changed.
Ä
resourceClaimsÌ"ÓResourceClaims defines which ResourceClaims may be shared among Pods in the Job. Pods consume the devices allocated to a PodGroup's claim by defining a claim in its own Spec.ResourceClaims that matches the PodGroup's claim exactly. The claim must have the same name and refer to the same ResourceClaim or ResourceClaimTemplate. At most 4 claims may be set, matching the limit on the resulting PodGroup. This list is immutable after creation: entries may neither be added, removed, nor modified.≤
array∫N
L
J#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupResourceClaim˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

Ò
schedulingConstraints◊
R#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupSchedulingConstraints"ÄSchedulingConstraints defines scheduling constraints (e.g. topology) for the Job's pods. This field is immutable after creation.
ó
schedulingPolicyÇ
M#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupSchedulingPolicy"∞SchedulingPolicy defines the scheduling policy for this Job. Exactly one of Basic or Gang must be set. This field is immutable after creation: the policy may not be added or removed. The policy variant (basic/gang) is frozen by hand-written validation; only schedulingPolicy.gang.minCount may be changed.
ñD
io.k8s.api.batch.v1.JobSpecˆC"7JobSpec describes how the job execution will look like.ötemplate≤
object £C
Ê
activeDeadlineSecondsÃint64"∂Specifies the duration in seconds relative to the startTime that the job may be continuously active before the system tries to terminate it; value must be positive integer. If a Job is suspended (at creation or through an update), this timer will effectively be stopped and reset when the Job is resumed again.≤	
integer
ˇ
backoffLimitÓint32"ÿSpecifies the number of retries before marking this job failed. Defaults to 6, unless backoffLimitPerIndex (only Indexed Job) is specified. When backoffLimitPerIndex is specified, backoffLimit defaults to 2147483647.≤	
integer
Å
backoffLimitPerIndexËint32"“Specifies the limit for the number of retries within an index before marking this index as failed. When enabled the number of failures per index is kept in the pod's batch.kubernetes.io/job-index-failure-count annotation. It can only be set when Job's completionMode=Indexed, and the Pod's restart policy is Never. The field is immutable.≤	
integer
û
completionModeã"˝completionMode specifies how Pod completions are tracked. It can be `NonIndexed` (default) or `Indexed`.

`NonIndexed` means that the Job is considered complete when there have been .spec.completions successfully completed Pods. Each Pod completion is homologous to each other.

`Indexed` means that the Pods of a Job get an associated completion index from 0 to (.spec.completions - 1), available in the annotation batch.kubernetes.io/job-completion-index. The Job is considered complete when there is one successfully completed Pod for each index. When value is `Indexed`, .spec.completions must be specified and `.spec.parallelism` must be less than or equal to 10^5. In addition, The Pod name takes the form `$(job-name)-$(index)-$(random-string)`, the Pod hostname takes the form `$(job-name)-$(index)`.

More completion modes can be added in the future. If the Job controller observes a mode that it doesn't recognize, which is possible during upgrades due to version skew, the controller skips updates for the Job.≤
string
—
completions¡int32"´Specifies the desired number of successfully finished pods the job should be run with.  Setting to null means that the success of any pod signals the success of all pods, and allows parallelism to have any positive value.  Setting to 1 means that parallelism is limited to 1 and the success of that pod signals the success of the job. More info: https://kubernetes.io/docs/concepts/workloads/controllers/jobs-run-to-completion/≤	
integer
Ê
	managedByÿ" ManagedBy field indicates the controller that manages a Job. The k8s Job controller reconciles jobs which don't have this field at all or the field value is the reserved string `kubernetes.io/job-controller`, but skips reconciling Jobs with a custom value for this field. The value must be a valid domain-prefixed path (e.g. acme.io/foo) - all characters before the first "/" must be a valid subdomain as defined by RFC 1123. All characters trailing the first "/" must be valid HTTP Path characters as defined by RFC 3986. The value cannot exceed 63 characters. This field is immutable.≤
string
π
manualSelector¶"ómanualSelector controls generation of pod labels and pod selectors. Leave `manualSelector` unset unless you are certain what you are doing. When false or unset, the system pick labels unique to this job and appends those labels to the pod template.  When true, the user is responsible for picking unique labels and specifying the selector.  Failure to pick a unique label may cause this and other jobs to not function correctly.  However, You may see `manualSelector=true` in jobs that were created with the old `extensions/v1beta1` API. More info: https://kubernetes.io/docs/concepts/workloads/controllers/jobs-run-to-completion/#specifying-your-own-pod-selector≤	
boolean
…
maxFailedIndexes¥int32"ûSpecifies the maximal number of failed indexes before marking the Job as failed, when backoffLimitPerIndex is set. Once the number of failed indexes exceeds this number the entire Job is marked as Failed and its execution is terminated. When left as null the job continues execution of all of its indexes and is marked with the `Complete` Job condition. It can only be specified when backoffLimitPerIndex is set. It can be null or up to completions. It is required and must be less than or equal to 10^4 when is completions greater than 10^5.≤	
integer
¶
parallelismñint32"ÄSpecifies the maximum desired number of pods the job should run at any given time. The actual number of pods running in steady state will be less than this number when ((.spec.completions - .status.successful) < .spec.parallelism), i.e. when the work left to do is less than max parallelism. More info: https://kubernetes.io/docs/concepts/workloads/controllers/jobs-run-to-completion/≤	
integer
Ò
podFailurePolicy‹
2#/definitions/io.k8s.api.batch.v1.PodFailurePolicy"•Specifies the policy of handling failed pods. In particular, it allows to specify the set of actions and conditions which need to be satisfied to take the associated action. If empty, the default behaviour applies - the counter of failed pods, represented by the jobs's .status.failed field, is incremented and it is checked against the backoffLimit. This field cannot be used in combination with restartPolicy=OnFailure.
°
podReplacementPolicyà"˙podReplacementPolicy specifies when to create replacement Pods. Possible values are: - TerminatingOrFailed means that we recreate pods
  when they are terminating (has a metadata.deletionTimestamp) or failed.
- Failed means to wait until a previously created Pod is fully terminated (has phase
  Failed or Succeeded) before creating a replacement Pod.

When using podFailurePolicy, Failed is the the only allowed value. TerminatingOrFailed and Failed are allowed values when podFailurePolicy is not in use.≤
string
Ã

schedulingΩ
<#/definitions/io.k8s.api.batch.v1.JobSchedulingConfiguration"¸scheduling defines the Workload-aware Scheduling configuration for this Job. When set, it specifies the scheduling policy (basic or gang), topology constraints, disruption mode, and shared resource claims. When omitted, the Job defaults to the basic scheduling policy, which behaves as standard pod-by-pod scheduling. This field is alpha-level and requires the WorkloadWithJob feature gate. This field is immutable, including whether it is set at all, only policy.gang.minCount may be changed after creation.
ù
selectorê
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"ÀA label query over pods that should match the pod count. Normally, the system sets this field for you. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/labels/#label-selectors
ø
successPolicy≠
/#/definitions/io.k8s.api.batch.v1.SuccessPolicy"˘successPolicy specifies the policy when the Job can be declared as succeeded. If empty, the default behavior applies - the Job is declared as succeeded only when the number of succeeded pods equals to the completions. When the field is specified, it must be immutable and works only for the Indexed Jobs. Once the Job meets the SuccessPolicy, the lingering pods are terminated.
ò
suspendå"˝suspend specifies whether the Job controller should create Pods or not. If a Job is created with suspend set to true, no Pods are created by the Job controller. If a Job is suspended after creation (i.e. the flag goes from false to true), the Job controller will delete all active Pods associated with this Job. Users must design their workload to gracefully handle this. Suspending a Job will reset the StartTime field of the Job, effectively resetting the ActiveDeadlineSeconds timer too. Defaults to false.≤	
boolean
´
templateû
0#/definitions/io.k8s.api.core.v1.PodTemplateSpec"ÈDescribes the pod that will be created when executing a job. The only allowed template.spec.restartPolicy values are "Never" or "OnFailure". More info: https://kubernetes.io/docs/concepts/workloads/controllers/jobs-run-to-completion/
ê
ttlSecondsAfterFinishedÙint32"ﬁttlSecondsAfterFinished limits the lifetime of a Job that has finished execution (either Complete or Failed). If this field is set, ttlSecondsAfterFinished after the Job finishes, it is eligible to be automatically deleted. When the Job is being deleted, its lifecycle guarantees (e.g. finalizers) will be honored. If this field is unset, the Job won't be automatically deleted. If this field is set to zero, the Job becomes eligible to be deleted immediately after it finishes.≤	
integer
ã$
io.k8s.api.batch.v1.JobStatusÈ#"0JobStatus represents the current state of a Job.≤
object ®#
•
activeöint32"ÑThe number of pending and running pods which are not terminating (without a deletionTimestamp). The value is zero for finished jobs.≤	
integer
‹
completedIndexes«"πcompletedIndexes holds the completed indexes when .spec.completionMode = "Indexed" in a text format. The indexes are represented as decimal integers separated by commas. The numbers are listed in increasing order. Three or more consecutive numbers are compressed and represented by the first and last element of the series, separated by a hyphen. For example, if the completed indexes are 1, 3, 4, 5 and 7, they are represented as "1,3-5,7".≤
string
¿
completionTime≠
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"ÒRepresents time when the job was completed. It is not guaranteed to be set in happens-before order across separate operations. It is represented in RFC3339 form and is in UTC. The completion time is set when the job finishes successfully, and only then. The value cannot be updated or removed. The value indicates the same or later point in time as the startTime field.


conditions·"•The latest available observations of an object's current state. When a Job fails, one of the conditions will have type "Failed" and status true. When a Job is suspended, one of the conditions will have type "Suspended" and status true; when the Job is resumed, the status of this condition will become false. When a Job is completed, one of the conditions will have type "Complete" and status true.

A job is considered finished when it is in a terminal condition, either "Complete" or "Failed". A Job cannot have both the "Complete" and "Failed" conditions. Additionally, it cannot be in the "Complete" and "FailureTarget" conditions. The "Complete", "Failed" and "FailureTarget" conditions cannot be disabled.

More info: https://kubernetes.io/docs/concepts/workloads/controllers/jobs-run-to-completion/≤
array∫2
0
.#/definitions/io.k8s.api.batch.v1.JobCondition˙#
x-kubernetes-list-type	atomic
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

p
failedfint32"QThe number of pods which reached phase Failed. The value increases monotonically.≤	
integer
ﬂ
failedIndexesÕ"øFailedIndexes holds the failed indexes when spec.backoffLimitPerIndex is set. The indexes are represented in the text format analogous as for the `completedIndexes` field, ie. they are kept as decimal integers separated by commas. The numbers are listed in increasing order. Three or more consecutive numbers are compressed and represented by the first and last element of the series, separated by a hyphen. For example, if the failed indexes are 1, 3, 4, 5 and 7, they are represented as "1,3-5,7". The set of failed indexes cannot overlap with the set of completed indexes.≤
string
å
readyÇint32"mThe number of active pods which have a Ready condition and are not terminating (without a deletionTimestamp).≤	
integer

	startTime‚
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"¶Represents time when the job controller started processing a job. When a Job is created in the suspended state, this field is not set until the first time it is resumed. This field is reset every time a Job is resumed from suspension. It is represented in RFC3339 form and is in UTC.

Once set, the field can only be removed when the job is suspended. The field cannot be modified while the job is unsuspended or finished.
’
	succeeded«int32"±The number of pods which reached phase Succeeded. The value increases monotonically for a given spec. However, it may decrease in reaction to scale down of elastic indexed jobs.≤	
integer
à
terminatingyint32"dThe number of pods which are terminating (in phase Pending or Running and have a deletionTimestamp).≤	
integer
Ø
uncountedTerminatedPodsì
9#/definitions/io.k8s.api.batch.v1.UncountedTerminatedPods"’uncountedTerminatedPods holds the UIDs of Pods that have terminated but the job controller hasn't yet accounted for in the status counters.

The job controller creates pods with a finalizer. When a pod terminates (succeeded or failed), the controller does three steps to account for it in the job status:

1. Add the pod UID to the arrays in this field. 2. Remove the pod finalizer. 3. Remove the pod UID from the arrays while increasing the corresponding
    counter.

Old jobs might not be tracked using this field, in which case the field remains null. The structure is empty for finished jobs.
‡
#io.k8s.api.batch.v1.JobTemplateSpec∏"QJobTemplateSpec describes the data a Job should have when created from a template≤
object ÷
˘
metadataÏ
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"™Standard object's metadata of the jobs created from this template. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
◊
specŒ
)#/definitions/io.k8s.api.batch.v1.JobSpec"†Specification of the desired behavior of the job. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
“
$io.k8s.api.batch.v1.PodFailurePolicy©"FPodFailurePolicy describes how failed pods influence the backoffLimit.örules≤
object  
«
rulesΩ"ÕA list of pod failure policy rules. The rules are evaluated in order. Once a rule matches a Pod failure, the remaining of the rules are ignored. When no rule matches the Pod failure, the default handling applies - the counter of pod failures is incremented and it is checked against the backoffLimit. At most 20 elements are allowed.≤
array∫:
8
6#/definitions/io.k8s.api.batch.v1.PodFailurePolicyRule˙#
x-kubernetes-list-type	atomic

˙
:io.k8s.api.batch.v1.PodFailurePolicyOnExitCodesRequirementª"∏PodFailurePolicyOnExitCodesRequirement describes the requirement for handling a failed pod based on its container exit codes. In particular, it lookups the .state.terminated.exitCode for each app container and init container status, represented by the .status.containerStatuses and .status.initContainerStatuses fields in the Pod status, respectively. Containers completed with success (exit code 0) are excluded from the requirement check.öoperatorövalues≤
object ›
˘
containerNameÁ"ŸRestricts the check for exit codes to the container with the specified name. When null, the rule applies to all containers. When specified, it should match one the container or initContainer names in the pod template.≤
string
ù
operatorê"ÇRepresents the relationship between the container exit code(s) and the specified values. Containers completed with success (exit code 0) are excluded from the requirement check. Possible values are:

- In: the requirement is satisfied if at least one container exit code
  (might be multiple if there are multiple containers not restricted
  by the 'containerName' field) is in the set of specified values.
- NotIn: the requirement is satisfied if at least one container exit code
  (might be multiple if there are multiple containers not restricted
  by the 'containerName' field) is not in the set of specified values.
Additional values are considered to be added in the future. Clients should react to an unknown operator by assuming the requirement is not satisfied.≤
string
æ
values≥"ÎSpecifies the set of values. Each returned container exit code (might be multiple in case of multiple containers) is checked against this set of values with respect to the operator. The list of values must be ordered and must not contain duplicates. Value '0' cannot be used for the In operator. At least one element is required. At most 255 elements are allowed.≤
array∫
int32≤	
integer˙ 
x-kubernetes-list-typeset

ò
:io.k8s.api.batch.v1.PodFailurePolicyOnPodConditionsPatternŸ"ePodFailurePolicyOnPodConditionsPattern describes a pattern for matching an actual pod condition type.ötype≤
object ‹
∫
statusØ"°Specifies the required Pod condition status. To match a pod condition it is required that the specified status equals the pod condition status. Defaults to True.≤
string
ú
typeì"ÖSpecifies the required Pod condition type. To match a pod condition it is required that specified type equals the pod condition type.≤
string
π
(io.k8s.api.batch.v1.PodFailurePolicyRuleå"™PodFailurePolicyRule describes how a pod failure is handled when the requirements are met. One of onExitCodes and onPodConditions, but not both, can be used in each rule.öaction≤
object «	
©
actionû"êSpecifies the action taken on a pod failure when the requirements are satisfied. Possible values are:

- FailJob: indicates that the pod's job is marked as Failed and all
  running pods are terminated.
- FailIndex: indicates that the pod's index is marked as Failed and will
  not be restarted.
- Ignore: indicates that the counter towards the .backoffLimit is not
  incremented and a replacement pod is created.
- Count: indicates that the pod is handled in the default way - the
  counter towards the .backoffLimit is incremented.
Additional values are considered to be added in the future. Clients should react to an unknown action by skipping the rule.≤
string
ì
onExitCodesÉ
H#/definitions/io.k8s.api.batch.v1.PodFailurePolicyOnExitCodesRequirement"7Represents the requirement on the container exit codes.
Ç
onPodConditionsÓ"ÏRepresents the requirement on the pod conditions. The requirement is represented as a list of pod condition patterns. The requirement is satisfied if at least one pattern matches an actual pod condition. At most 20 elements are allowed.≤
array∫L
J
H#/definitions/io.k8s.api.batch.v1.PodFailurePolicyOnPodConditionsPattern˙#
x-kubernetes-list-type	atomic

Á
!io.k8s.api.batch.v1.SuccessPolicy¡"eSuccessPolicy describes when a Job can be declared as succeeded based on the success of some indexes.örules≤
object √
¿
rules∂"…rules represents the list of alternative rules for the declaring the Jobs as successful before `.status.succeeded >= .spec.completions`. Once any of the rules are met, the "SuccessCriteriaMet" condition is added, and the lingering pods are removed. The terminal state for such a Job has the "Complete" condition. Additionally, these rules are evaluated in order; Once the Job meets one of the rules, other rules are ignored. At most 20 elements are allowed.≤
array∫7
5
3#/definitions/io.k8s.api.batch.v1.SuccessPolicyRule˙#
x-kubernetes-list-type	atomic

”
%io.k8s.api.batch.v1.SuccessPolicyRule©"úSuccessPolicyRule describes rule for declaring a Job as succeeded. Each rule must have at least one of the "succeededIndexes" or "succeededCount" specified.≤
object ˚

ä
succeededCount˜int32"·succeededCount specifies the minimal required size of the actual set of the succeeded indexes for the Job. When succeededCount is used along with succeededIndexes, the check is constrained only to the set of indexes specified by succeededIndexes. For example, given that succeededIndexes is "1-4", succeededCount is "3", and completed indexes are "1", "3", and "5", the Job isn't declared as succeeded because only "1" and "3" indexes are considered in that rules. When this field is null, this doesn't default to any value and is never evaluated at any time. When specified it needs to be a positive integer.≤	
integer
Î
succeededIndexes÷"»succeededIndexes specifies the set of indexes which need to be contained in the actual set of the succeeded indexes for the Job. The list of indexes must be within 0 to ".spec.completions-1" and must not contain duplicates. At least one element is required. The indexes are represented as intervals separated by commas. The intervals can be a decimal integer or a pair of decimal integers separated by a hyphen. The number are listed in represented by the first and last element of the series, separated by a hyphen. For example, if the completed indexes are 1, 3, 4, 5 and 7, they are represented as "1,3-5,7". When this field is null, this field doesn't default to any value and is never evaluated at any time.≤
string
î
+io.k8s.api.batch.v1.UncountedTerminatedPods‰"rUncountedTerminatedPods holds UIDs of Pods that have terminated but haven't been accounted in Job status counters.≤
object ·
j
failed`"!failed holds UIDs of failed Pods.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset

s
	succeededf"'succeeded holds UIDs of succeeded Pods.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset

˝

3io.k8s.api.core.v1.AWSElasticBlockStoreVolumeSource≈
"°Represents a Persistent Disk resource in AWS.

An AWS EBS disk must exist before mounting to a container. The disk must also be in the same AWS zone as the kubelet. An AWS EBS disk can only be mounted as read/write once. AWS EBS volumes support ownership management and SELinux relabeling.övolumeID≤
object á
“
fsType«"πfsType is the filesystem type of the volume that you want to mount. Tip: Ensure that the filesystem type is supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://kubernetes.io/docs/concepts/storage/volumes#awselasticblockstore≤
string
µ
	partitionßint32"ëpartition is the partition in the volume that you want to mount. If omitted, the default is to mount by volume name. Examples: For volume /dev/sda1, you specify the partition as "1". Similarly, the volume partition for /dev/sda is "0" (or you can leave the property empty).≤	
integer
¥
readOnlyß"òreadOnly value true will force the readOnly setting in VolumeMounts. More info: https://kubernetes.io/docs/concepts/storage/volumes#awselasticblockstore≤	
boolean
¿
volumeID≥"•volumeID is unique ID of the persistent disk resource in AWS (Amazon EBS volume). More info: https://kubernetes.io/docs/concepts/storage/volumes#awselasticblockstore≤
string
Ÿ
io.k8s.api.core.v1.Affinityπ"1Affinity is a group of affinity scheduling rules.≤
object ˜
v
nodeAffinityf
-#/definitions/io.k8s.api.core.v1.NodeAffinity"5Describes node affinity scheduling rules for the pod.
¥
podAffinity§
,#/definitions/io.k8s.api.core.v1.PodAffinity"tDescribes pod affinity scheduling rules (e.g. co-locate this pod in the same node, zone, etc. as some other pod(s)).
≈
podAntiAffinity±
0#/definitions/io.k8s.api.core.v1.PodAntiAffinity"}Describes pod anti-affinity scheduling rules (e.g. avoid putting this pod in the same node, zone, etc. as some other pod(s)).
ˆ
"io.k8s.api.core.v1.AppArmorProfileœ"?AppArmorProfile defines a pod or container's AppArmor settings.ötype≤
object É
Å
localhostProfileÏ"ﬁlocalhostProfile indicates a profile loaded on the node that should be used. The profile must be preconfigured on the node to work. Must match the loaded name of the profile. Must be set if and only if type is "Localhost".≤
string
¸
typeÛ"Âtype indicates which kind of AppArmor profile will be applied. Valid options are:
  Localhost - a profile pre-loaded on the node.
  RuntimeDefault - the container runtime's default profile.
  Unconfined - no AppArmor enforcement.≤
string˙r
x-kubernetes-unions[Y- discriminator: type
  fields-to-discriminateBy:
    localhostProfile: LocalhostProfile

ò
!io.k8s.api.core.v1.AttachedVolumeÚ"4AttachedVolume describes a volume attached to a nodeönameö
devicePath≤
object ô
e

devicePathW"JDevicePath represents the device path where the volume should be available≤
string
0
name("Name of the attached volume≤
string
Â
(io.k8s.api.core.v1.AzureDiskVolumeSource∏"TAzureDisk represents an Azure Data Disk mount on the host and bind mount to the pod.ödiskNameödiskURI≤
object æ
^
cachingModeO"BcachingMode is the Host Caching mode: None, Read Only, Read Write.≤
string
R
diskNameF"9diskName is the Name of the data disk in the blob storage≤
string
K
diskURI@"3diskURI is the URI of data disk in the blob storage≤
string
 
fsTypeø"±fsType is Filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified.≤
string
È
kind‡"“kind expected values are Shared: multiple blob disks per storage account  Dedicated: single blob disk per storage account  Managed: azure managed data disk (only in managed availability set). defaults to shared≤
string
Å
readOnlyu"greadOnly Defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
â
2io.k8s.api.core.v1.AzureFilePersistentVolumeSource“"WAzureFile represents an Azure File Service mount on the host and bind mount to the pod.ö
secretNameö	shareName≤
object —
Å
readOnlyu"greadOnly defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
l

secretName^"QsecretName is the name of secret that contains Azure Storage Account Name and Key≤
string
ü
secretNamespaceã"~secretNamespace is the namespace of the secret that contains Azure Storage Account Name and Key default is the same as the Pod≤
string
;
	shareName."!shareName is the azure Share Name≤
string
ﬁ
(io.k8s.api.core.v1.AzureFileVolumeSource±"WAzureFile represents an Azure File Service mount on the host and bind mount to the pod.ö
secretNameö	shareName≤
object ∞
Å
readOnlyu"greadOnly defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
m

secretName_"RsecretName is the  name of secret that contains Azure Storage Account Name and Key≤
string
;
	shareName."!shareName is the azure share Name≤
string
µ	
io.k8s.api.core.v1.Bindingñ	"YBinding ties one object to another; for example, a pod is bound to a node by a scheduler.ötarget≤
object —
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
}
targets
0#/definitions/io.k8s.api.core.v1.ObjectReference"?The target object that you want to bind to the standard object.˙O
x-kubernetes-group-version-kind,*- group: ""
  kind: Binding
  version: v1

˙
,io.k8s.api.core.v1.CSIPersistentVolumeSource…"CRepresents storage that is managed by an external CSI volume driverödriverövolumeHandle≤
object ›
ã
controllerExpandSecretRefÌ
0#/definitions/io.k8s.api.core.v1.SecretReference"∏controllerExpandSecretRef is a reference to the secret object containing sensitive information to pass to the CSI driver to complete the CSI ControllerExpandVolume call. This field is optional, and may be empty if no secret is required. If the secret object contains more than one secret, all secrets are passed.
≠
controllerPublishSecretRefé
0#/definitions/io.k8s.api.core.v1.SecretReference"ŸcontrollerPublishSecretRef is a reference to the secret object containing sensitive information to pass to the CSI driver to complete the CSI ControllerPublishVolume and ControllerUnpublishVolume calls. This field is optional, and may be empty if no secret is required. If the secret object contains more than one secret, all secrets are passed.
Y
driverO"Bdriver is the name of the driver to use for this volume. Required.≤
string
Ñ
fsTypez"mfsType to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs".≤
string
˜
nodeExpandSecretRefﬂ
0#/definitions/io.k8s.api.core.v1.SecretReference"™nodeExpandSecretRef is a reference to the secret object containing sensitive information to pass to the CSI driver to complete the CSI NodeExpandVolume call. This field is optional, may be omitted if no secret is required. If the secret object contains more than one secret, all secrets are passed.
ï
nodePublishSecretRef¸
0#/definitions/io.k8s.api.core.v1.SecretReference"«nodePublishSecretRef is a reference to the secret object containing sensitive information to pass to the CSI driver to complete the CSI NodePublishVolume and NodeUnpublishVolume calls. This field is optional, and may be empty if no secret is required. If the secret object contains more than one secret, all secrets are passed.
°
nodeStageSecretRefä
0#/definitions/io.k8s.api.core.v1.SecretReference"’nodeStageSecretRef is a reference to the secret object containing sensitive information to pass to the CSI driver to complete the CSI NodeStageVolume and NodeStageVolume and NodeUnstageVolume calls. This field is optional, and may be empty if no secret is required. If the secret object contains more than one secret, all secrets are passed.
s
readOnlyg"YreadOnly value to pass to ControllerPublishVolumeRequest. Defaults to false (read/write).≤	
boolean
[
volumeAttributesG"*volumeAttributes of the volume to publish.™
≤
string≤
object
≤
volumeHandle°"ìvolumeHandle is the unique volume name returned by the CSI volume plugin‚Äôs CreateVolume to refer to the volume on all subsequent calls. Required.≤
string
‰	
"io.k8s.api.core.v1.CSIVolumeSourceΩ	"TRepresents a source location of a volume to mount, managed by an external CSI driverödriver≤
object œ
¢
driveró"âdriver is the name of the CSI driver that handles this volume. Consult with your admin for the correct name as registered in the cluster.≤
string
¬
fsType∑"©fsType to mount. Ex. "ext4", "xfs", "ntfs". If not provided, the empty value is passed to the associated CSI driver which will determine the default filesystem to apply.≤
string
•
nodePublishSecretRefå
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"“nodePublishSecretRef is a reference to the secret object containing sensitive information to pass to the CSI driver to complete the CSI NodePublishVolume and NodeUnpublishVolume calls. This field is optional, and  may be empty if no secret is required. If the secret object contains more than one secret, all secret references are passed.
v
readOnlyj"\readOnly specifies a read-only configuration for the volume. Defaults to false (read/write).≤	
boolean
¬
volumeAttributes≠"èvolumeAttributes stores driver-specific properties that are passed to the CSI driver. Consult your driver's documentation for supported values.™
≤
string≤
object
Æ
io.k8s.api.core.v1.Capabilitiesä"<Adds and removes POSIX capabilities from running containers.≤
object Ω
[
addT"Added capabilities≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

^
dropV"Removed capabilities≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

Ó

/io.k8s.api.core.v1.CephFSPersistentVolumeSource∫
"çRepresents a Ceph Filesystem mount that lasts the lifetime of a pod Cephfs volumes do not support ownership management or SELinux relabeling.ömonitors≤
object ê	
Ÿ
monitorsÃ"âmonitors is Required: Monitors is a collection of Ceph monitors More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

m
pathe"Xpath is Optional: Used as the mounted root, rather than the full Ceph tree, default is /≤
string
⁄
readOnlyÕ"æreadOnly is Optional: Defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts. More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤	
boolean
Ã

secretFileΩ"ØsecretFile is Optional: SecretFile is the path to key ring for User, default is /etc/ceph/user.secret More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤
string
Û
	secretRefÂ
0#/definitions/io.k8s.api.core.v1.SecretReference"∞secretRef is Optional: SecretRef is reference to the authentication secret for User, default is empty. More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it
†
useró"âuser is Optional: User is the rados user name, default is admin More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤
string
È

%io.k8s.api.core.v1.CephFSVolumeSourceø
"çRepresents a Ceph Filesystem mount that lasts the lifetime of a pod Cephfs volumes do not support ownership management or SELinux relabeling.ömonitors≤
object ï	
Ÿ
monitorsÃ"âmonitors is Required: Monitors is a collection of Ceph monitors More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

m
pathe"Xpath is Optional: Used as the mounted root, rather than the full Ceph tree, default is /≤
string
⁄
readOnlyÕ"æreadOnly is Optional: Defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts. More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤	
boolean
Ã

secretFileΩ"ØsecretFile is Optional: SecretFile is the path to key ring for User, default is /etc/ceph/user.secret More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤
string
¯
	secretRefÍ
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"∞secretRef is Optional: SecretRef is reference to the authentication secret for User, default is empty. More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it
†
useró"âuser is optional: User is the rados user name, default is admin More info: https://examples.k8s.io/volumes/cephfs/README.md#how-to-use-it≤
string
 
/io.k8s.api.core.v1.CinderPersistentVolumeSourceñ"ÎRepresents a cinder volume resource in Openstack. A Cinder volume must exist before mounting to a container. The volume must also be in the same region as the kubelet. Cinder volumes support ownership management and SELinux relabeling.övolumeID≤
object é
ä
fsTypeˇ"ÒfsType Filesystem type to mount. Must be a filesystem type supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://examples.k8s.io/mysql-cinder-pd/README.md≤
string
Õ
readOnly¿"±readOnly is Optional: Defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts. More info: https://examples.k8s.io/mysql-cinder-pd/README.md≤	
boolean
¶
	secretRefò
0#/definitions/io.k8s.api.core.v1.SecretReference"dsecretRef is Optional: points to a secret object containing parameters used to connect to OpenStack.
Ö
volumeIDy"lvolumeID used to identify the volume in cinder. More info: https://examples.k8s.io/mysql-cinder-pd/README.md≤
string
ø
%io.k8s.api.core.v1.CinderVolumeSourceï"ÎRepresents a cinder volume resource in Openstack. A Cinder volume must exist before mounting to a container. The volume must also be in the same region as the kubelet. Cinder volumes support ownership management and SELinux relabeling.övolumeID≤
object ç
ë
fsTypeÜ"¯fsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://examples.k8s.io/mysql-cinder-pd/README.md≤
string
¿
readOnly≥"§readOnly defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts. More info: https://examples.k8s.io/mysql-cinder-pd/README.md≤	
boolean
´
	secretRefù
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"dsecretRef is optional: points to a secret object containing parameters used to connect to OpenStack.
Ö
volumeIDy"lvolumeID used to identify the volume in cinder. More info: https://examples.k8s.io/mysql-cinder-pd/README.md≤
string

!io.k8s.api.core.v1.ClientIPConfig "QClientIPConfig represents the configurations of Client IP based session affinity.≤
object Ë
Â
timeoutSeconds“int32"ºtimeoutSeconds specifies the seconds of ClientIP type session sticky time. The value must be >0 && <=86400(for 1 day) if ServiceAffinity == "ClientIP". Default value is 10800(for 3 hours).≤	
integer
È
/io.k8s.api.core.v1.ClusterTrustBundleProjectionµ"åClusterTrustBundleProjection describes how to select a set of ClusterTrustBundle objects and project their contents into the pod filesystem.öpath≤
object ê

º
labelSelector™
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"ÂSelect all ClusterTrustBundles that match this label selector.  Only has effect if signerName is set.  Mutually-exclusive with name.  If unset, interpreted as "match nothing".  If set but empty, interpreted as "match everything".
~
namev"iSelect a single ClusterTrustBundle by object name.  Mutually-exclusive with signerName and labelSelector.≤
string
∫
optional≠"ûIf true, don't block pod startup if the referenced ClusterTrustBundle(s) aren't available.  If using name, then the named ClusterTrustBundle is allowed not to exist.  If using signerName, then the combination of signerName and labelSelector is allowed to match zero ClusterTrustBundles.≤	
boolean
L
pathD"7Relative path from the volume root to write the bundle.≤
string
 

signerNameª"≠Select all ClusterTrustBundles that match this signer name. Mutually-exclusive with name.  The contents of all selected ClusterTrustBundles will be unified and deduplicated.≤
string
ˆ
userÌint64"◊user is Optional: The owner UID of the created file. If specified, the item-level user field takes precedence over defaultUser. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
˙
io.k8s.api.core.v1.ConfigMapŸ"7ConfigMap holds configuration data for pods to consume.≤
object Ω
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
´

binaryDataú"¯BinaryData contains the binary data. Each key must consist of alphanumeric characters, '-', '_' or '.'. BinaryData can contain byte sequences that are not in the UTF-8 range. The keys stored in BinaryData must not overlap with the ones in the Data field, this is enforced during validation process. Using this field will require 1.10+ apiserver and kubelet. Note: BinaryData keys are not currently propagated to container env vars via ConfigMapKeyRef or ConfigMapRef env sources; only Data keys are used.™
byte≤
string≤
object
œ
data∆"®Data contains the configuration data. Each key must consist of alphanumeric characters, '-', '_' or '.'. Values with non-UTF-8 byte sequences must use the BinaryData field. The keys stored in Data must not overlap with the keys in the BinaryData field, this is enforced during validation process.™
≤
string≤
object
Ë
	immutable⁄"ÀImmutable, if set to true, ensures that data stored in the ConfigMap cannot be updated (only object metadata can be modified). If not set to true, the field can be modified at any time. Defaulted to nil.≤	
boolean
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙Q
x-kubernetes-group-version-kind.,- group: ""
  kind: ConfigMap
  version: v1

Ã
%io.k8s.api.core.v1.ConfigMapEnvSource¢"ìConfigMapEnvSource selects a ConfigMap to populate the environment variables with.

The contents of the target ConfigMap's Data field will represent the key-value pairs as environment variables. Keys in the BinaryData field are not currently propagated to container env vars.≤
object ˝
±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
G
optional;"-Specify whether the ConfigMap must be defined≤	
boolean
´
'io.k8s.api.core.v1.ConfigMapKeySelectorˇ"Selects a key from a ConfigMap.ökey≤
object §
ô
keyë"ÉThe key to select from the ConfigMap's Data field. Keys in the BinaryData field are not currently propagated to container env vars.≤
string
±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
R
optionalF"8Specify whether the ConfigMap or its key must be defined≤	
boolean˙"
x-kubernetes-map-type	atomic

Ù
 io.k8s.api.core.v1.ConfigMapListœ"CConfigMapList is a resource containing a list of ConfigMap objects.öitems≤
object õ
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
f
items]" Items is the list of ConfigMaps.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.ConfigMap
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
≥
metadata¶
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"gMore info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙U
x-kubernetes-group-version-kind20- group: ""
  kind: ConfigMapList
  version: v1

∫
,io.k8s.api.core.v1.ConfigMapNodeConfigSourceâ"ﬂConfigMapNodeConfigSource contains the information to reference a ConfigMap as a config source for the Node. This API is deprecated since 1.22: https://git.k8s.io/enhancements/keps/sig-node/281-dynamic-kubelet-configurationö	namespaceönameökubeletConfigKey≤
object Ú
π
kubeletConfigKey§"ñKubeletConfigKey declares which key of the referenced ConfigMap corresponds to the KubeletConfiguration structure This field is required in all cases.≤
string
p
nameh"[Name is the metadata.name of the referenced ConfigMap. This field is required in all cases.≤
string

	namespacer"eNamespace is the metadata.namespace of the referenced ConfigMap. This field is required in all cases.≤
string
±
resourceVersionù"èResourceVersion is the metadata.ResourceVersion of the referenced ConfigMap. This field is forbidden in Node.Spec, and required in Node.Status.≤
string
å
uidÑ"wUID is the metadata.UID of the referenced ConfigMap. This field is forbidden in Node.Spec, and required in Node.Status.≤
string
ç
&io.k8s.api.core.v1.ConfigMapProjection‚
"ÂAdapts a ConfigMap into a projected volume.

The contents of the target ConfigMap's Data field will be presented in a projected volume as files using the keys in the Data field as the file names, unless the items element is populated with specific mappings of keys to paths. Note that this is identical to a configmap volume source without the default mode.≤
object Î
÷
itemsÃ"Ëitems if unspecified, each key-value pair in the Data field of the referenced ConfigMap will be projected into the volume as a file whose name is the key and content is the value. If specified, the listed keys will be projected into the specified paths, and unlisted keys will not be present. If a key is specified which is not present in the ConfigMap, the volume setup will error unless it is marked optional. Paths must be relative and may not contain the '..' path or start with '..'.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.KeyToPath˙#
x-kubernetes-list-type	atomic

±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
\
optionalP"Boptional specify whether the ConfigMap or its keys must be defined≤	
boolean
ç
(io.k8s.api.core.v1.ConfigMapVolumeSource‡"≈Adapts a ConfigMap into a volume.

The contents of the target ConfigMap's Data field will be presented in a volume as files using the keys in the Data field as the file names, unless the items element is populated with specific mappings of keys to paths. ConfigMap volumes support ownership management and SELinux relabeling.≤
object â
˘
defaultModeÈint32"”defaultMode is optional: mode bits used to set permissions on created files by default. Must be an octal value between 0000 and 0777 or a decimal value between 0 and 511. YAML accepts both octal and decimal values, JSON requires decimal values for mode bits. Defaults to 0644. Directories within the path are not affected by this setting. This might be in conflict with other options that affect the file mode, like fsGroup, and the result can be other mode bits set.≤	
integer
ü
defaultUserèint64"˘defaultUser is Optional: The owner UID of the created files by default. The defaultUser field is only used as a fallback when the item-level user field is unset. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
÷
itemsÃ"Ëitems if unspecified, each key-value pair in the Data field of the referenced ConfigMap will be projected into the volume as a file whose name is the key and content is the value. If specified, the listed keys will be projected into the specified paths, and unlisted keys will not be present. If a key is specified which is not present in the ConfigMap, the volume setup will error unless it is marked optional. Paths must be relative and may not contain the '..' path or start with '..'.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.KeyToPath˙#
x-kubernetes-list-type	atomic

±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
\
optionalP"Boptional specify whether the ConfigMap or its keys must be defined≤	
boolean
ÛP
io.k8s.api.core.v1.Container“P"AA single application container that you want to run within a pod.öname≤
object ˘O
ÿ
argsœ"åArguments to the entrypoint. The container image's CMD is used if this is not provided. Variable references $(VAR_NAME) are expanded using the container's environment. If a variable cannot be resolved, the reference in the input string will be unchanged. Double $$ are reduced to a single $, which allows for escaping the $(VAR_NAME) syntax: i.e. "$$(VAR_NAME)" will produce the string literal "$(VAR_NAME)". Escaped references will never be expanded, regardless of whether the variable exists or not. Cannot be updated. More info: https://kubernetes.io/docs/tasks/inject-data-application/define-command-argument-container/#running-a-command-in-a-shell≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

Ù
commandË"•Entrypoint array. Not executed within a shell. The container image's ENTRYPOINT is used if this is not provided. Variable references $(VAR_NAME) are expanded using the container's environment. If a variable cannot be resolved, the reference in the input string will be unchanged. Double $$ are reduced to a single $, which allows for escaping the $(VAR_NAME) syntax: i.e. "$$(VAR_NAME)" will produce the string literal "$(VAR_NAME)". Escaped references will never be expanded, regardless of whether the variable exists or not. Cannot be updated. More info: https://kubernetes.io/docs/tasks/inject-data-application/define-command-argument-container/#running-a-command-in-a-shell≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

¨
env§"IList of environment variables to set in the container. Cannot be updated.≤
array∫+
)
'#/definitions/io.k8s.api.core.v1.EnvVar˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

–
envFromƒ"‹List of sources to populate environment variables in the container. The keys defined within a source may consist of any printable ASCII characters except '='. When a key exists in multiple sources, the value associated with the last source will take precedence. Values defined by an Env with a duplicate key will take precedence. Cannot be updated.≤
array∫2
0
.#/definitions/io.k8s.api.core.v1.EnvFromSource˙#
x-kubernetes-list-type	atomic

ê
imageÜ"¯Container image name. More info: https://kubernetes.io/docs/concepts/containers/images This field is optional to allow higher level config management to default or override container images in workload controllers like Deployments and StatefulSets.≤
string
á
imagePullPolicyÛ"ÂImage pull policy. One of Always, Never, IfNotPresent. Defaults to Always if :latest tag is specified, or IfNotPresent otherwise. Cannot be updated. More info: https://kubernetes.io/docs/concepts/containers/images#updating-images≤
string
®
	lifecycleö
*#/definitions/io.k8s.api.core.v1.Lifecycle"lActions that the management system should take in response to container lifecycle events. Cannot be updated.
Ç
livenessProbe
&#/definitions/io.k8s.api.core.v1.Probe"≈Periodic probe of container liveness. Container will be restarted if the probe fails. Cannot be updated. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#container-probes
ï
nameå"Name of the container specified as a DNS_LABEL. Each container in a pod must have a unique name (DNS_LABEL). Cannot be updated.≤
string
û
portsî"îList of ports to expose from the container. Not specifying a port here DOES NOT prevent that port from being exposed. Any port which is listening on the default "0.0.0.0" address inside a container will be accessible from the network. Modifying this array with strategic merge patch may corrupt the data. For more information See https://github.com/kubernetes/kubernetes/issues/108255. Cannot be updated.≤
array∫2
0
.#/definitions/io.k8s.api.core.v1.ContainerPort˙;
x-kubernetes-list-map-keys- containerPort
- protocol
˙ 
x-kubernetes-list-typemap
˙0
x-kubernetes-patch-merge-keycontainerPort
˙'
x-kubernetes-patch-strategymerge

°
readinessProbeé
&#/definitions/io.k8s.api.core.v1.Probe"„Periodic probe of container service readiness. Container will be removed from service endpoints if the probe fails. Cannot be updated. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#container-probes
‹
resizePolicyÀ"\Resources resize policy for the container. This field cannot be set on ephemeral containers.≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.ContainerResizePolicy˙#
x-kubernetes-list-type	atomic

‚
	resources‘
5#/definitions/io.k8s.api.core.v1.ResourceRequirements"öCompute Resources required by this container. Cannot be updated. More info: https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/
Ô
restartPolicy›"œRestartPolicy defines the restart behavior of individual containers in a pod. This overrides the pod-level restart policy. When this field is not specified, the restart behavior is defined by the Pod's restart policy and the container type. Additionally, setting the RestartPolicy as "Always" for the init container will have the following effect: this init container will be continually restarted on exit until all regular containers have terminated. Once all regular containers have completed, all init containers with restartPolicy "Always" will be shut down. This lifecycle differs from normal init containers and is often referred to as a "sidecar" container. Although this init container still starts in the init container sequence, it does not wait for the container to complete before proceeding to the next init container. Instead, the next init container starts immediately after this init container is started, or after any startupProbe has successfully completed.≤
string
Ï
restartPolicyRules’"ÊRepresents a list of rules to be checked to determine if the container should be restarted on exit. The rules are evaluated in order. Once a rule matches a container exit condition, the remaining rules are ignored. If no rule matches the container exit condition, the Container-level restart policy determines the whether the container is restarted or not. Constraints on the rules: - At most 20 rules are allowed. - Rules can have the same action. - Identical rules are not forbidden in validations. When rules are specified, container MUST set RestartPolicy explicitly even it if matches the Pod's RestartPolicy.≤
array∫9
7
5#/definitions/io.k8s.api.core.v1.ContainerRestartRule˙#
x-kubernetes-list-type	atomic

…
securityContextµ
0#/definitions/io.k8s.api.core.v1.SecurityContext"ÄSecurityContext defines the security options the container should be run with. If set, the fields of SecurityContext override the equivalent fields of PodSecurityContext. More info: https://kubernetes.io/docs/tasks/configure-pod-container/security-context/
‘
startupProbe√
&#/definitions/io.k8s.api.core.v1.Probe"òStartupProbe indicates that the Pod has successfully initialized. If specified, no other probes are executed until this completes successfully. If this probe fails, the Pod will be restarted, just as if the livenessProbe failed. This can be used to provide different probe parameters at the beginning of a Pod's lifecycle, when it might take a long time to load data or warm a cache, than during steady-state operation. This cannot be updated. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#container-probes
œ
stdin≈"∂Whether this container should allocate a buffer for stdin in the container runtime. If this is not set, reads from stdin in the container will always result in EOF. Default is false.≤	
boolean
◊
	stdinOnce…"∫Whether the container runtime should close the stdin channel after it has been opened by a single attach. When stdin is true the stdin stream will remain open across multiple attach sessions. If stdinOnce is set to true, stdin is opened on container start, is empty until the first client attaches to stdin, and then remains open and accepts data until the client disconnects, at which time stdin is closed and remains closed until the container is restarted. If this flag is false, a container processes that reads from stdin will never receive an EOF. Default is false≤	
boolean
≈
terminationMessagePath™"úOptional: Path at which the file to which the container's termination message will be written is mounted into the container's filesystem. Message written is intended to be brief final status, such as an assertion failure message. Will be truncated by the node if greater than 4096 bytes. The total message length across all containers will be limited to 12kb. Defaults to /dev/termination-log. Cannot be updated.≤
string
Ê
terminationMessagePolicy…"ªIndicate how the termination message should be populated. File will use the contents of terminationMessagePath to populate the container status message on both success and failure. FallbackToLogsOnError will use the last chunk of container log output if the termination message file is empty and the container exited with an error. The log output is limited to 2048 bytes or 80 lines, whichever is smaller. Defaults to File. Cannot be updated.≤
string
Å
ttyz"lWhether this container should allocate a TTY for itself, also requires 'stdin' to be true. Default is false.≤	
boolean
∆
volumeDevices¥"GvolumeDevices is the list of block devices to be used by the container.≤
array∫1
/
-#/definitions/io.k8s.api.core.v1.VolumeDevice˙-
x-kubernetes-list-map-keys- devicePath
˙ 
x-kubernetes-list-typemap
˙-
x-kubernetes-patch-merge-keydevicePath
˙'
x-kubernetes-patch-strategymerge

√
volumeMounts≤"HPod volumes to mount into the container's filesystem. Cannot be updated.≤
array∫0
.
,#/definitions/io.k8s.api.core.v1.VolumeMount˙,
x-kubernetes-list-map-keys- mountPath
˙ 
x-kubernetes-list-typemap
˙,
x-kubernetes-patch-merge-key
mountPath
˙'
x-kubernetes-patch-strategymerge

¿

workingDir±"£Container's working directory. If not specified, the container runtime's default will be used, which might be configured in the container image. Cannot be updated.≤
string
•
3io.k8s.api.core.v1.ContainerExtendedResourceRequestÌ"vContainerExtendedResourceRequest has the mapping of container name, extended resource name to the device request name.öcontainerNameöresourceNameörequestName≤
object π
M
containerName<"/The name of the container requesting resources.≤
string
|
requestNamem"`The name of the request in the special ResourceClaim which corresponds to the extended resource.≤
string
j
resourceNameZ"MThe name of the extended resource in that container which gets backed by DRA.≤
string
Û
!io.k8s.api.core.v1.ContainerImageÕ"Describe a container image≤
object ¢
‹
names“"èNames by which this image is known. e.g. ["kubernetes.example/hyperkube:v1.0.7", "cloud-vendor.registry.example/cloud-vendor/hyperkube:v1.0.7"]≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

A
	sizeBytes4int64"The size of the image in bytes.≤	
integer
ﬁ
 io.k8s.api.core.v1.ContainerPortπ">ContainerPort represents a network port in a single container.öcontainerPort≤
object ⁄
à
containerPortwint32"bNumber of port to expose on the pod's IP address. This must be a valid port number, 0 < x < 65536.≤	
integer
A
hostIP7"*What host IP to bind the external port to.≤
string
Â
hostPortÿint32"¬Number of port to expose on the host. If specified, this must be a valid port number, 0 < x < 65536. If HostNetwork is specified, this must match ContainerPort. Most containers do not need this.≤	
integer
∆
nameΩ"ØIf specified, this must be an IANA_SVC_NAME and unique within the pod. Each named port in a pod must have a unique name. Name for the port that can be referred to by services.≤
string
Y
protocolM"@Protocol for port. Must be UDP, TCP, or SCTP. Defaults to "TCP".≤
string
±
(io.k8s.api.core.v1.ContainerResizePolicyÑ"JContainerResizePolicy represents resource resize policy for the container.öresourceNameörestartPolicy≤
object ä
~
resourceNamen"aName of the resource to which this resource resize policy applies. Supported values: cpu, memory.≤
string
á
restartPolicyv"iRestart policy to apply when specified resource is resized. If not specified, it defaults to NotRequired.≤
string
ª
'io.k8s.api.core.v1.ContainerRestartRuleè"?ContainerRestartRule describes how a container exit is handled.öaction≤
object ∂
©
actionû"êSpecifies the action taken on a container exit if the requirements are satisfied. The only possible value is "Restart" to restart the container.≤
string
á
	exitCodesz
@#/definitions/io.k8s.api.core.v1.ContainerRestartRuleOnExitCodes"6Represents the exit codes to check on container exits.
—
2io.k8s.api.core.v1.ContainerRestartRuleOnExitCodesö"qContainerRestartRuleOnExitCodes describes the condition for handling an exited container based on its exit codes.öoperator≤
object ç
’
operator»"∫Represents the relationship between the container exit code(s) and the specified values. Possible values are: - In: the requirement is satisfied if the container exit code is in the
  set of specified values.
- NotIn: the requirement is satisfied if the container exit code is
  not in the set of specified values.≤
string
≤
valuesß"`Specifies the set of values to check for container exit codes. At most 255 elements are allowed.≤
array∫
int32≤	
integer˙ 
x-kubernetes-list-typeset

û
!io.k8s.api.core.v1.ContainerState¯"•ContainerState holds a possible state of container. Only one of its members may be specified. If none of them is specified, the default one is ContainerStateWaiting.≤
object ¡
f
running[
6#/definitions/io.k8s.api.core.v1.ContainerStateRunning"!Details about a running container
o

terminateda
9#/definitions/io.k8s.api.core.v1.ContainerStateTerminated"$Details about a terminated container
f
waiting[
6#/definitions/io.k8s.api.core.v1.ContainerStateWaiting"!Details about a waiting container

(io.k8s.api.core.v1.ContainerStateRunning√"8ContainerStateRunning is a running state of a container.≤
object {
y
	startedAtl
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"1Time at which the container was last (re-)started
¶
+io.k8s.api.core.v1.ContainerStateTerminatedˆ">ContainerStateTerminated is a terminated state of a container.öexitCode≤
object ú
R
containerIDC"6Container's ID in the format '<type>://<container_id>'≤
string
W
exitCodeKint32"6Exit status from the last termination of the container≤	
integer
t

finishedAtf
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"+Time at which the container last terminated
O
messageD"7Message regarding the last termination of the container≤
string
P
reasonF"9(brief) reason from the last termination of the container≤
string
P
signalFint32"1Signal from the last termination of the container≤	
integer
Å
	startedAtt
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"9Time at which previous execution of the container started
ê
(io.k8s.api.core.v1.ContainerStateWaiting„"8ContainerStateWaiting is a waiting state of a container.≤
object ö
O
messageD"7Message regarding why the container is not yet running.≤
string
G
reason="0(brief) reason the container is not yet running.≤
string
• 
"io.k8s.api.core.v1.ContainerStatus˛"JContainerStatus contains details for the current status of this container.önameöreadyörestartCountöimageöimageID≤
object Û
œ
allocatedResources∏"ËAllocatedResources represents the compute resources allocated for this container by the node. Kubelet sets this value to Container.Resources.Requests upon successful pod admission and after successfully admitting desired pod resize.™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
€
allocatedResourcesStatusæ"[AllocatedResourcesStatus represents the status of various resources allocated for this Pod.≤
array∫3
1
/#/definitions/io.k8s.api.core.v1.ResourceStatus˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

›
containerIDÕ"øContainerID is the ID of the container in the format '<type>://<container_id>'. Where type is a container runtime identifier, returned from Version call of CRI API (for example "containerd").≤
string
ã
imageÅ"ÛImage is the name of container image that the container is running. The container image may not match the image used in the PodSpec, as it may have been resolved by the runtime. More info: https://kubernetes.io/docs/concepts/containers/images.≤
string
¬
imageID∂"®ImageID is the image ID of the container's image. The image ID may not match the image ID of the image used in the PodSpec, as it may have been resolved by the runtime.≤
string
ã
	lastState˝
/#/definitions/io.k8s.api.core.v1.ContainerState"…LastTerminationState holds the last termination state of the container to help debug container crashes and restarts. This field is not populated if the container is still running and RestartCount is 0.
∏
nameØ"°Name is a DNS_LABEL representing the unique name of the container. Each container in a pod must have a unique name across all container types. Cannot be updated.≤
string
˜
readyÌ"ﬁReady specifies whether the container is currently passing its readiness check. The value will change as readiness probes keep executing. If no readiness probes are specified, this field defaults to true once the container is fully started (see Started field).

The value is typically used to determine whether a container is ready to accept traffic.≤	
boolean
˛
	resources
5#/definitions/io.k8s.api.core.v1.ResourceRequirements"∂Resources represents the compute resource requests and limits that have been successfully enacted on the running container after it has been started or has been successfully resized.
≠
restartCountúint32"ÜRestartCount holds the number of times the container has been restarted. Kubelet makes an effort to always increment the value, but there are cases when the state may be lost due to node restarts and then the value may be reset to 0. The value is never negative.≤	
integer
á
started˚"ÏStarted indicates whether the container has finished its postStart lifecycle hook and passed its startup probe. Initialized as false, becomes true after startupProbe is considered successful. Resets to false when the container is restarted, or if kubelet loses state temporarily. In both cases, startup probes will run again. Is always true when no startupProbe is defined and container is running and has passed the postStart lifecycle hook. The null value must be treated the same as false.≤	
boolean
x
stateo
/#/definitions/io.k8s.api.core.v1.ContainerState"<State holds details about the container's current condition.
Z

stopSignalL"?StopSignal reports the effective stop signal for this container≤
string
ù
userî
.#/definitions/io.k8s.api.core.v1.ContainerUser"bUser represents user identity information initially attached to the first process of the container
ô
volumeMountsà"Status of volume mounts.≤
array∫6
4
2#/definitions/io.k8s.api.core.v1.VolumeMountStatus˙,
x-kubernetes-list-map-keys- mountPath
˙ 
x-kubernetes-list-typemap
˙,
x-kubernetes-patch-merge-key
mountPath
˙'
x-kubernetes-patch-strategymerge

˘
 io.k8s.api.core.v1.ContainerUser‘"2ContainerUser represents user identity information≤
object ë
é
linuxÑ
3#/definitions/io.k8s.api.core.v1.LinuxContainerUser"ÃLinux holds user identity information initially attached to the first process of the containers in Linux. Note that the actual running identity can be changed if the process has enough privilege to do so.
¡
!io.k8s.api.core.v1.DaemonEndpointõ"CDaemonEndpoint contains information about a single Daemon endpoint.öPort≤
object A
?
Port7int32""Port number of the given endpoint.≤	
integer
˝
(io.k8s.api.core.v1.DownwardAPIProjection–"ôRepresents downward API info for projecting into a projected volume. Note that this is identical to a downwardAPI volume source without the default mode.≤
object •
¢
itemsò")Items is a list of DownwardAPIVolume file≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.DownwardAPIVolumeFile˙#
x-kubernetes-list-type	atomic

‘
(io.k8s.api.core.v1.DownwardAPIVolumeFileß"XDownwardAPIVolumeFile represents information to create the file containing the pod fieldöpath≤
object ∑

´
fieldRefû
4#/definitions/io.k8s.api.core.v1.ObjectFieldSelector"fRequired: Selects a field of the pod: only annotations, labels, name, namespace and uid are supported.
ª
mode≤int32"úOptional: mode bits used to set permissions on this file, must be an octal value between 0000 and 0777 or a decimal value between 0 and 511. YAML accepts both octal and decimal values, JSON requires decimal values for mode bits. If not specified, the volume defaultMode will be used. This might be in conflict with other options that affect the file mode, like fsGroup, and the result can be other mode bits set.≤	
integer
ﬁ
path’"«Required: Path is  the relative path name of the file to be created. Must not be absolute or contain the '..' path. Must be utf-8 encoded. The first item of the relative path must not start with '..'≤
string
Ó
resourceFieldRefŸ
6#/definitions/io.k8s.api.core.v1.ResourceFieldSelector"ûSelects a resource of the container: only resources limits and requests (limits.cpu, limits.memory, requests.cpu and requests.memory) are currently supported.
ˆ
userÌint64"◊user is Optional: The owner UID of the created file. If specified, the item-level user field takes precedence over defaultUser. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
Ã	
*io.k8s.api.core.v1.DownwardAPIVolumeSourceù	"ìDownwardAPIVolumeSource represents a volume containing downward API info. Downward API volumes support ownership management and SELinux relabeling.≤
object ¯
¨
defaultModeúint32"ÜOptional: mode bits to use on created files by default. Must be a Optional: mode bits used to set permissions on created files by default. Must be an octal value between 0000 and 0777 or a decimal value between 0 and 511. YAML accepts both octal and decimal values, JSON requires decimal values for mode bits. Defaults to 0644. Directories within the path are not affected by this setting. This might be in conflict with other options that affect the file mode, like fsGroup, and the result can be other mode bits set.≤	
integer
ü
defaultUserèint64"˘defaultUser is Optional: The owner UID of the created files by default. The defaultUser field is only used as a fallback when the item-level user field is unset. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
§
itemsö"+Items is a list of downward API volume file≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.DownwardAPIVolumeFile˙#
x-kubernetes-list-type	atomic

√
'io.k8s.api.core.v1.EmptyDirVolumeSourceó"uRepresents an empty directory for a pod. Empty directory volumes support ownership management and SELinux relabeling.≤
object ë

ó
mediumå"˛medium represents what type of storage medium should back this directory. The default is "" which means to use the node's default medium. Must be an empty string (default) or Memory. More info: https://kubernetes.io/docs/concepts/storage/volumes#emptydir≤
string
Ù
modeÎint32"’mode specifies the permission bits for the emptyDir directory, in numeric notation (e.g., 0755, 01777). Must be a value between 0000 and 01777. If not specified, defaults to 0777. This might be in conflict with other options that affect the file mode, like fsGroup. If fsGroup is specified, the fsGroup permissions will override the mode specified here. This field has no effect on Windows. This field is alpha and requires EmptyDirVolumeMode featuregate to be enabled.≤	
integer
˝
	sizeLimitÔ
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity"ØsizeLimit is the total amount of local storage required for this EmptyDir volume. The size limit is also applicable for memory medium. The maximum usage on memory medium EmptyDir would be the minimum value between the SizeLimit specified here and the sum of memory limits of all containers in a pod. The default is nil which means that the limit is undefined. More info: https://kubernetes.io/docs/concepts/storage/volumes#emptydir
§
"io.k8s.api.core.v1.EndpointAddress˝"jEndpointAddress is a tuple that describes single IP address. Deprecated: This API is deprecated in v1.33+.öip≤
object ÿ
6
hostname*"The Hostname of this endpoint≤
string
∂
ipØ"°The IP of this endpoint. May not be loopback (127.0.0.0/8 or ::1), link-local (169.254.0.0/16 or fe80::/10), or link-local multicast (224.0.0.0/24 or ff02::/16).≤
string
w
nodeNamek"^Optional: Node hosting this endpoint. This can be used to determine endpoints local to a node.≤
string
l
	targetRef_
0#/definitions/io.k8s.api.core.v1.ObjectReference"+Reference to object providing the endpoint.˙"
x-kubernetes-map-type	atomic

¢
io.k8s.api.core.v1.EndpointPort˛
"cEndpointPort is a tuple that describes a single port. Deprecated: This API is deprecated in v1.33+.öport≤
object ﬁ	
â
appProtocol˘"ÎThe application protocol for this port. This is used as a hint for implementations to offer richer behavior for protocols that they understand. This field follows standard Kubernetes label syntax. Valid values are either:

* Un-prefixed protocol names - reserved for IANA standard service names (as per RFC-6335 and https://www.iana.org/assignments/service-names).

* Kubernetes-defined prefixed names:
  * 'kubernetes.io/h2c' - HTTP/2 prior knowledge over cleartext as described in https://www.rfc-editor.org/rfc/rfc9113.html#name-starting-http-2-with-prior-
  * 'kubernetes.io/ws'  - WebSocket over cleartext as described in https://www.rfc-editor.org/rfc/rfc6455
  * 'kubernetes.io/wss' - WebSocket over TLS as described in https://www.rfc-editor.org/rfc/rfc6455

* Other protocols should use implementation-defined prefixed names such as mycompany.com/my-custom-protocol.≤
string
¨
name£"ïThe name of this port.  This must match the 'name' field in the corresponding ServicePort. Must be a DNS_LABEL. Optional only if one port is defined.≤
string
=
port5int32" The port number of the endpoint.≤	
integer
b
protocolV"IThe IP protocol for this port. Must be UDP, TCP, or SCTP. Default is TCP.≤
string˙"
x-kubernetes-map-type	atomic

ü

!io.k8s.api.core.v1.EndpointSubset˘	"€EndpointSubset is a group of addresses with a common set of ports. The expanded set of endpoints is the Cartesian product of Addresses x Ports. For example, given:

	{
	  Addresses: [{"ip": "10.10.1.1"}, {"ip": "10.10.2.2"}],
	  Ports:     [{"name": "a", "port": 8675}, {"name": "b", "port": 309}]
	}

The resulting set of endpoints can be viewed as:

	a: [ 10.10.1.1:8675, 10.10.2.2:8675 ],
	b: [ 10.10.1.1:309, 10.10.2.2:309 ]

Deprecated: This API is deprecated in v1.33+.≤
object å
ë
	addressesÉ"ôIP addresses which offer the related ports that are marked as ready. These endpoints should be considered safe for load balancers and clients to utilize.≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.EndpointAddress˙#
x-kubernetes-list-type	atomic

œ
notReadyAddressesπ"œIP addresses which offer the related ports but are not currently marked as ready because they have not yet finished starting, have recently failed a readiness check, or have recently failed a liveness check.≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.EndpointAddress˙#
x-kubernetes-list-type	atomic

£
portsô"3Port numbers available on the related IP addresses.≤
array∫1
/
-#/definitions/io.k8s.api.core.v1.EndpointPort˙#
x-kubernetes-list-type	atomic

§
io.k8s.api.core.v1.EndpointsÉ"ÙEndpoints is a collection of endpoints that implement the actual service. Example:

	 Name: "mysvc",
	 Subsets: [
	   {
	     Addresses: [{"ip": "10.10.1.1"}, {"ip": "10.10.2.2"}],
	     Ports: [{"name": "a", "port": 8675}, {"name": "b", "port": 309}]
	   },
	   {
	     Addresses: [{"ip": "10.10.3.3"}],
	     Ports: [{"name": "a", "port": 93}, {"name": "b", "port": 76}]
	   },
	]

Endpoints is a legacy API and does not contain information about all Service features. Use discoveryv1.EndpointSlice for complete information about Service endpoints.

Deprecated: This API is deprecated in v1.33+. Use discoveryv1.EndpointSlice.≤
object ©
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
‘
subsets»"ﬂThe set of all endpoints is the union of all subsets. Addresses are placed into subsets according to the IPs they share. A single address with multiple ports, some of which are ready and some of which are not (because they come from different containers) will result in the address being displayed in different subsets for the different ports. No address will appear in both Addresses and NotReadyAddresses in the same subset. Sets of addresses and ports that comprise a service.≤
array∫3
1
/#/definitions/io.k8s.api.core.v1.EndpointSubset˙#
x-kubernetes-list-type	atomic
˙Q
x-kubernetes-group-version-kind.,- group: ""
  kind: Endpoints
  version: v1

í	
 io.k8s.api.core.v1.EndpointsListÌ"SEndpointsList is a list of endpoints. Deprecated: This API is deprecated in v1.33+.öitems≤
object ©
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
X
itemsO"List of endpoints.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.Endpoints
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙U
x-kubernetes-group-version-kind20- group: ""
  kind: EndpointsList
  version: v1

”
 io.k8s.api.core.v1.EnvFromSourceÆ"EEnvFromSource represents the source of a set of ConfigMaps or Secrets≤
object ÿ
c
configMapRefS
3#/definitions/io.k8s.api.core.v1.ConfigMapEnvSource"The ConfigMap to select from
î
prefixâ"|Optional text to prepend to the name of each environment variable. May consist of any printable ASCII characters except '='.≤
string
Z
	secretRefM
0#/definitions/io.k8s.api.core.v1.SecretEnvSource"The Secret to select from
ç
io.k8s.api.core.v1.EnvVarÔ"AEnvVar represents an environment variable present in a Container.öname≤
object ñ
p
nameh"[Name of the environment variable. May consist of any printable ASCII characters except '='.≤
string
ç
valueÉ"ıVariable references $(VAR_NAME) are expanded using the previously defined environment variables in the container and any service environment variables. If a variable cannot be resolved, the reference in the input string will be unchanged. Double $$ are reduced to a single $, which allows for escaping the $(VAR_NAME) syntax: i.e. "$$(VAR_NAME)" will produce the string literal "$(VAR_NAME)". Escaped references will never be expanded, regardless of whether the variable exists or not. Defaults to "".≤
string
ë
	valueFromÉ
-#/definitions/io.k8s.api.core.v1.EnvVarSource"RSource for the environment variable's value. Cannot be used if value is not empty.
Ω
io.k8s.api.core.v1.EnvVarSourceô"<EnvVarSource represents a source for the value of an EnvVar.≤
object Ã
i
configMapKeyRefV
5#/definitions/io.k8s.api.core.v1.ConfigMapKeySelector"Selects a key of a ConfigMap.
û
fieldRefë
4#/definitions/io.k8s.api.core.v1.ObjectFieldSelector"ÿSelects a field of the pod: supports metadata.name, metadata.namespace, `metadata.labels['<KEY>']`, `metadata.annotations['<KEY>']`, spec.nodeName, spec.serviceAccountName, status.hostIP, status.podIP, status.podIPs.
û

fileKeyRefè
0#/definitions/io.k8s.api.core.v1.FileKeySelector"[FileKeyRef selects a key of the env file. Requires the EnvFiles feature gate to be enabled.
§
resourceFieldRefè
6#/definitions/io.k8s.api.core.v1.ResourceFieldSelector"‘Selects a resource of the container: only resources limits and requests (limits.cpu, limits.memory, limits.ephemeral-storage, requests.cpu, requests.memory and requests.ephemeral-storage) are currently supported.
v
secretKeyReff
2#/definitions/io.k8s.api.core.v1.SecretKeySelector"0Selects a key of a secret in the pod's namespace
ΩB
%io.k8s.api.core.v1.EphemeralContainerìB"íAn EphemeralContainer is a temporary container that you may add to an existing Pod for user-initiated activities such as debugging. Ephemeral containers have no resource or scheduling guarantees, and they will not be restarted when they exit or when a Pod is removed or restarted. The kubelet may evict a Pod if an ephemeral container causes the Pod to exceed its resource allocation.

To add an ephemeral container, use the ephemeralcontainers subresource of an existing Pod. Ephemeral containers may not be removed or restarted.öname≤
object Ë=
Œ
args≈"ÇArguments to the entrypoint. The image's CMD is used if this is not provided. Variable references $(VAR_NAME) are expanded using the container's environment. If a variable cannot be resolved, the reference in the input string will be unchanged. Double $$ are reduced to a single $, which allows for escaping the $(VAR_NAME) syntax: i.e. "$$(VAR_NAME)" will produce the string literal "$(VAR_NAME)". Escaped references will never be expanded, regardless of whether the variable exists or not. Cannot be updated. More info: https://kubernetes.io/docs/tasks/inject-data-application/define-command-argument-container/#running-a-command-in-a-shell≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

Í
commandﬁ"õEntrypoint array. Not executed within a shell. The image's ENTRYPOINT is used if this is not provided. Variable references $(VAR_NAME) are expanded using the container's environment. If a variable cannot be resolved, the reference in the input string will be unchanged. Double $$ are reduced to a single $, which allows for escaping the $(VAR_NAME) syntax: i.e. "$$(VAR_NAME)" will produce the string literal "$(VAR_NAME)". Escaped references will never be expanded, regardless of whether the variable exists or not. Cannot be updated. More info: https://kubernetes.io/docs/tasks/inject-data-application/define-command-argument-container/#running-a-command-in-a-shell≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

¨
env§"IList of environment variables to set in the container. Cannot be updated.≤
array∫+
)
'#/definitions/io.k8s.api.core.v1.EnvVar˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

–
envFromƒ"‹List of sources to populate environment variables in the container. The keys defined within a source may consist of any printable ASCII characters except '='. When a key exists in multiple sources, the value associated with the last source will take precedence. Values defined by an Env with a duplicate key will take precedence. Cannot be updated.≤
array∫2
0
.#/definitions/io.k8s.api.core.v1.EnvFromSource˙#
x-kubernetes-list-type	atomic

l
imagec"VContainer image name. More info: https://kubernetes.io/docs/concepts/containers/images≤
string
á
imagePullPolicyÛ"ÂImage pull policy. One of Always, Never, IfNotPresent. Defaults to Always if :latest tag is specified, or IfNotPresent otherwise. Cannot be updated. More info: https://kubernetes.io/docs/concepts/containers/images#updating-images≤
string
m
	lifecycle`
*#/definitions/io.k8s.api.core.v1.Lifecycle"2Lifecycle is not allowed for ephemeral containers.
k
livenessProbeZ
&#/definitions/io.k8s.api.core.v1.Probe"0Probes are not allowed for ephemeral containers.
©
name†"íName of the ephemeral container specified as a DNS_LABEL. This name must be unique among all containers, init containers and ephemeral containers.≤
string
∏
portsÆ"/Ports are not allowed for ephemeral containers.≤
array∫2
0
.#/definitions/io.k8s.api.core.v1.ContainerPort˙;
x-kubernetes-list-map-keys- containerPort
- protocol
˙ 
x-kubernetes-list-typemap
˙0
x-kubernetes-patch-merge-keycontainerPort
˙'
x-kubernetes-patch-strategymerge

l
readinessProbeZ
&#/definitions/io.k8s.api.core.v1.Probe"0Probes are not allowed for ephemeral containers.
™
resizePolicyô"*Resources resize policy for the container.≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.ContainerResizePolicy˙#
x-kubernetes-list-type	atomic

¡
	resources≥
5#/definitions/io.k8s.api.core.v1.ResourceRequirements"zResources are not allowed for ephemeral containers. Ephemeral containers use spare resources already allocated to the pod.
≤
restartPolicy†"íRestart policy for the container to manage the restart behavior of each container within a pod. You cannot set this field on ephemeral containers.≤
string
ú
restartPolicyRulesÖ"ñRepresents a list of rules to be checked to determine if the container should be restarted on exit. You cannot set this field on ephemeral containers.≤
array∫9
7
5#/definitions/io.k8s.api.core.v1.ContainerRestartRule˙#
x-kubernetes-list-type	atomic

á
securityContextÛ
0#/definitions/io.k8s.api.core.v1.SecurityContext"æOptional: SecurityContext defines the security options the ephemeral container should be run with. If set, the fields of SecurityContext override the equivalent fields of PodSecurityContext.
j
startupProbeZ
&#/definitions/io.k8s.api.core.v1.Probe"0Probes are not allowed for ephemeral containers.
œ
stdin≈"∂Whether this container should allocate a buffer for stdin in the container runtime. If this is not set, reads from stdin in the container will always result in EOF. Default is false.≤	
boolean
◊
	stdinOnce…"∫Whether the container runtime should close the stdin channel after it has been opened by a single attach. When stdin is true the stdin stream will remain open across multiple attach sessions. If stdinOnce is set to true, stdin is opened on container start, is empty until the first client attaches to stdin, and then remains open and accepts data until the client disconnects, at which time stdin is closed and remains closed until the container is restarted. If this flag is false, a container processes that reads from stdin will never receive an EOF. Default is false≤	
boolean
‘
targetContainerNameº"ÆIf set, the name of the container from PodSpec that this ephemeral container targets. The ephemeral container will be run in the namespaces (IPC, PID, etc) of this container. If not set then the ephemeral container uses the namespaces configured in the Pod spec.

The container runtime must implement support for this feature. If the runtime does not support namespace targeting then the result of setting this field is undefined.≤
string
≈
terminationMessagePath™"úOptional: Path at which the file to which the container's termination message will be written is mounted into the container's filesystem. Message written is intended to be brief final status, such as an assertion failure message. Will be truncated by the node if greater than 4096 bytes. The total message length across all containers will be limited to 12kb. Defaults to /dev/termination-log. Cannot be updated.≤
string
Ê
terminationMessagePolicy…"ªIndicate how the termination message should be populated. File will use the contents of terminationMessagePath to populate the container status message on both success and failure. FallbackToLogsOnError will use the last chunk of container log output if the termination message file is empty and the container exited with an error. The log output is limited to 2048 bytes or 80 lines, whichever is smaller. Defaults to File. Cannot be updated.≤
string
Å
ttyz"lWhether this container should allocate a TTY for itself, also requires 'stdin' to be true. Default is false.≤	
boolean
∆
volumeDevices¥"GvolumeDevices is the list of block devices to be used by the container.≤
array∫1
/
-#/definitions/io.k8s.api.core.v1.VolumeDevice˙-
x-kubernetes-list-map-keys- devicePath
˙ 
x-kubernetes-list-typemap
˙-
x-kubernetes-patch-merge-keydevicePath
˙'
x-kubernetes-patch-strategymerge

˝
volumeMountsÏ"ÅPod volumes to mount into the container's filesystem. Subpath mounts are not allowed for ephemeral containers. Cannot be updated.≤
array∫0
.
,#/definitions/io.k8s.api.core.v1.VolumeMount˙,
x-kubernetes-list-map-keys- mountPath
˙ 
x-kubernetes-list-typemap
˙,
x-kubernetes-patch-merge-key
mountPath
˙'
x-kubernetes-patch-strategymerge

¿

workingDir±"£Container's working directory. If not specified, the container runtime's default will be used, which might be configured in the container image. Cannot be updated.≤
string
Ë	
(io.k8s.api.core.v1.EphemeralVolumeSourceª	"JRepresents an ephemeral volume that is handled by a normal storage driver.≤
object ‡
›
volumeClaimTemplate≈
>#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimTemplate"ÇWill be used to create a stand-alone PVC to provision the volume. The pod in which this EphemeralVolumeSource is embedded will be the owner of the PVC, i.e. the PVC will be deleted together with the pod.  The name of the PVC will be `<pod name>-<volume name>` where `<volume name>` is the name from the `PodSpec.Volumes` array entry. Pod validation will reject the pod if the concatenated name is not valid for a PVC (for example, too long).

An existing PVC with that name that is not owned by the pod will *not* be used for the pod to avoid using an unrelated volume by mistake. Starting the pod is then blocked until the unrelated PVC is removed. If such a pre-created PVC is meant to be used by the pod, the PVC has to updated with an owner reference to the pod once the pod exists. Normally this should not be necessary, but it may be useful when manually reconstructing a broken cluster.

This field is read-only and no changes will be made by Kubernetes to the PVC after it has been created.

Required, must not be nil.
Ù
io.k8s.api.core.v1.Event◊"âEvent is a report of an event somewhere in the cluster.  Events have a limited retention time and triggers and messages may evolve with time.  Event consumers should not rely on the timing of an event with a given Reason reflecting a consistent underlying trigger, or the continued existence of events with that Reason.  Events should be treated as informative, best-effort, supplemental data.ömetadataöinvolvedObject≤
object –
V
actionL"?What action was taken/failed regarding to the Regarding object.≤
string
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
J
countAint32",The number of times this event has occurred.≤	
integer
u
	eventTimeh
<#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.MicroTime"(Time when this Event was first observed.
¶
firstTimestampì
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"XThe time at which the event was first recorded. (Time of server receipt is in TypeMeta.)
j
involvedObjectX
0#/definitions/io.k8s.api.core.v1.ObjectReference"$The object that this event is about.
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
ï
lastTimestampÉ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"HThe time at which the most recent occurrence of this event was recorded.
U
messageJ"=A human-readable description of the status of this operation.≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ô
reasoné"ÄThis should be a short, machine understandable string that gives the reason for the transition into the object's current status.≤
string
r
relatedg
0#/definitions/io.k8s.api.core.v1.ObjectReference"3Optional secondary object for more complex actions.
p
reportingComponentZ"MName of the controller that emitted this Event, e.g. `kubernetes.io/kubelet`.≤
string
U
reportingInstance@"3ID of the controller instance, e.g. `kubelet-xyzf`.≤
string
é
seriesÉ
,#/definitions/io.k8s.api.core.v1.EventSeries"SData about the Event series this event represents or nil if it's a singleton Event.
è
sourceÑ
,#/definitions/io.k8s.api.core.v1.EventSource"TThe component reporting this event. Should be a short machine understandable string.
a
typeY"LType of this event (Normal, Warning), new types could be added in the future≤
string˙M
x-kubernetes-group-version-kind*(- group: ""
  kind: Event
  version: v1

Õ
io.k8s.api.core.v1.EventList¨"EventList is a list of events.öitems≤
object °
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
P
itemsG"List of events≤
array∫*
(
&#/definitions/io.k8s.api.core.v1.Event
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙Q
x-kubernetes-group-version-kind.,- group: ""
  kind: EventList
  version: v1

Å
io.k8s.api.core.v1.EventSeriesﬁ"qEventSeries contain information on series of events, i.e. thing that was/is happening continuously for some time.≤
object ‹
`
countWint32"BNumber of occurrences in this series up to the last heartbeat time≤	
integer
x
lastObservedTimed
<#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.MicroTime"$Time of the last occurrence observed
Î
io.k8s.api.core.v1.EventSource»".EventSource contains information for an event.≤
object â
F
	component9",Component from which the event is generated.≤
string
?
host7"*Node name on which the event is generated.≤
string
„

$io.k8s.api.core.v1.EvictionResponder∫
"ÊEvictionResponder allows you to specify the responder reacting to an Eviction. Responders should observe and communicate through the Eviction Resource API to help with the graceful eviction of a target (e.g. termination of a pod).önameöpriority≤
object ã
õ
nameí"Ñname allows you to identify the responder responding to the Eviction.

It must be a valid domain-prefixed key (such as "acme.io/foo"). Domain names *.k8s.io and *.kubernetes.io are reserved. This field must be unique for each responder. This field is required.≤
string
Í
priority›int32"«priority for this responder. Higher priorities are selected first by the evictionrequest-controller. If there are responders with the same priority, the responder whose domain name comes first in the alphabetical higher domain order, will be picked. This means that the top domain labels are compared alphabetically first, followed by the lower domain labels. The key is compared last.

The responder that is the managing controller of the pod should set the value of this field to 10000 to allow both for preemption or fallback registration by other responders.

The minimum value is 0 and the maximum value is 100000. The interval 0-999 is reserved for responders with *.k8s.io suffix. This field is required.≤	
integer˙"
x-kubernetes-map-type	atomic

¡
io.k8s.api.core.v1.ExecActionü"1ExecAction describes a "run in container" action.≤
object ›
⁄
commandŒ"ãCommand is the command line to execute inside the container, the working directory for the command  is root ('/') in the container's filesystem. The command is simply exec'd, it is not run inside a shell, so traditional shell instructions ('|', etc) won't work. To use a shell, you need to explicitly call out to that shell. Exit status of 0 is treated as live/healthy and non-zero is unhealthy.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

¯
!io.k8s.api.core.v1.FCVolumeSource“"´Represents a Fibre Channel volume. Fibre Channel volumes can only be mounted as read/write once. Fibre Channel volumes support ownership management and SELinux relabeling.≤
object ï
Œ
fsType√"µfsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified.≤
string
A
lun:int32"%lun is Optional: FC target lun number≤	
integer
è
readOnlyÇ"treadOnly is Optional: Defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
à

targetWWNsz"8targetWWNs is Optional: FC target worldwide names (WWNs)≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

·
wwids◊"îwwids Optional: FC volume world wide identifiers (wwids) Either wwids or combination of targetWWNs and lun must be set, but not both simultaneously.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

æ
"io.k8s.api.core.v1.FileKeySelectoró".FileKeySelector selects a key of the env file.ö
volumeNameöpathökey≤
object ô
ú
keyî"ÜThe key within the env file. An invalid key will prevent the pod from starting. The keys defined within a source may consist of any printable ASCII characters except '='. During Alpha stage of the EnvFiles feature gate, the key size is limited to 128 characters.≤
string
ã
optional˛"ÔSpecify whether the file or its key must be defined. If the file or key does not exist, then the env var is not published. If optional is set to true and the specified key does not exist, the environment variable will not be set in the Pod's containers.

If optional is set to false and the specified key does not exist, an error will be returned during Pod creation.≤	
boolean
ó
pathé"ÄThe path within the volume from which to select the file. Must be relative and may not contain the '..' path or start with '..'.≤
string
P

volumeNameB"5The name of the volume mount containing the env file.≤
string˙"
x-kubernetes-map-type	atomic

”
-io.k8s.api.core.v1.FlexPersistentVolumeSource°"ÉFlexPersistentVolumeSource represents a generic persistent volume resource that is provisioned/attached using an exec based plugin.ödriver≤
object É
O
driverE"8driver is the name of the driver to use for this volume.≤
string
“
fsType«"πfsType is the Filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". The default filesystem depends on FlexVolume script.≤
string
k
options`"Coptions is Optional: this field holds extra command options if any.™
≤
string≤
object
è
readOnlyÇ"treadOnly is Optional: defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
€
	secretRefÕ
0#/definitions/io.k8s.api.core.v1.SecretReference"òsecretRef is Optional: SecretRef is reference to the secret object containing sensitive information to pass to the plugin scripts. This may be empty if no secret object is specified. If the secret object contains more than one secret, all secrets are passed to the plugin scripts.
≤
#io.k8s.api.core.v1.FlexVolumeSourceä"hFlexVolume represents a generic volume resource that is provisioned/attached using an exec based plugin.ödriver≤
object à
O
driverE"8driver is the name of the driver to use for this volume.≤
string
“
fsType«"πfsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". The default filesystem depends on FlexVolume script.≤
string
k
options`"Coptions is Optional: this field holds extra command options if any.™
≤
string≤
object
è
readOnlyÇ"treadOnly is Optional: defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
‡
	secretRef“
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"òsecretRef is Optional: secretRef is reference to the secret object containing sensitive information to pass to the plugin scripts. This may be empty if no secret object is specified. If the secret object contains more than one secret, all secrets are passed to the plugin scripts.
è
&io.k8s.api.core.v1.FlockerVolumeSource‰"√Represents a Flocker volume mounted by the Flocker agent. One and only one of datasetName and datasetUUID should be set. Flocker volumes do not support ownership management or SELinux relabeling.≤
object è
ò
datasetNameà"{datasetName is Name of the dataset stored as metadata -> name on the dataset for Flocker should be considered as deprecated≤
string
r
datasetUUIDc"VdatasetUUID is the UUID of the dataset. This is unique identifier of a Flocker dataset≤
string
Ë
0io.k8s.api.core.v1.GCEPersistentDiskVolumeSource≥"¡Represents a Persistent Disk resource in Google Compute Engine.

A GCE PD must exist before mounting to a container. The disk must also be in the same GCE project and zone as the kubelet. A GCE PD can only be mounted as read/write once or read-only many times. GCE PDs support ownership management and SELinux relabeling.öpdName≤
object ◊
À
fsType¿"≤fsType is filesystem type of the volume that you want to mount. Tip: Ensure that the filesystem type is supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://kubernetes.io/docs/concepts/storage/volumes#gcepersistentdisk≤
string
Ü
	partition¯int32"‚partition is the partition in the volume that you want to mount. If omitted, the default is to mount by volume name. Examples: For volume /dev/sda1, you specify the partition as "1". Similarly, the volume partition for /dev/sda is "0" (or you can leave the property empty). More info: https://kubernetes.io/docs/concepts/storage/volumes#gcepersistentdisk≤	
integer
º
pdName±"£pdName is unique name of the PD resource in GCE. Used to identify the disk in GCE. More info: https://kubernetes.io/docs/concepts/storage/volumes#gcepersistentdisk≤
string
æ
readOnly±"¢readOnly here will force the ReadOnly setting in VolumeMounts. Defaults to false. More info: https://kubernetes.io/docs/concepts/storage/volumes#gcepersistentdisk≤	
boolean
Ë
io.k8s.api.core.v1.GRPCAction∆"8GRPCAction specifies an action involving a GRPC service.öport≤
object ˆ
ö
modeë"Émode specifies the connection mode for the gRPC health probe. Set to "TLS" to use TLS without certificate verification. Set to "Plaintext" to use a plaintext (insecure) connection explicitly. If not specified, the probe uses a plaintext (insecure) connection.≤
string
e
port]int32"HPort number of the gRPC service. Number must be in the range 1 to 65535.≤	
integer
Ô
service„"’Service is the name of the service to place in the gRPC HealthCheckRequest (see https://github.com/grpc/grpc/blob/master/doc/health-checking.md).

If this is not specified, the default behavior is defined by gRPC.≤
string
‰
&io.k8s.api.core.v1.GitRepoVolumeSourceπ"˜Represents a volume that is populated with the contents of a git repository. Git repo volumes do not support ownership management. Git repo volumes support SELinux relabeling.

DEPRECATED: GitRepo is deprecated. To provision a container with a git repo, mount an EmptyDir into an InitContainer that clones the repo using git, then mount the EmptyDir into the Pod's container.ö
repository≤
object £
ú
	directoryé"Ädirectory is the target directory name. Must not contain or start with '..'.  If '.' is supplied, the volume directory will be the git repository.  Otherwise, if specified, the volume will contain the git repository in the subdirectory with the given name.≤
string
0

repository""repository is the URL≤
string
P
revisionD"7revision is the commit hash for the specified revision.≤
string
Ñ
2io.k8s.api.core.v1.GlusterfsPersistentVolumeSourceÕ"ãRepresents a Glusterfs mount that lasts the lifetime of a pod. Glusterfs volumes do not support ownership management or SELinux relabeling.ö	endpointsöpath≤
object ù
ß
	endpointsô"ãendpoints is the endpoint name that details Glusterfs topology. More info: https://examples.k8s.io/volumes/glusterfs/README.md#create-a-pod≤
string
ï
endpointsNamespace˛"endpointsNamespace is the namespace that contains Glusterfs endpoint. If this field is empty, the EndpointNamespace defaults to the same namespace as the bound PVC. More info: https://examples.k8s.io/volumes/glusterfs/README.md#create-a-pod≤
string
É
path{"npath is the Glusterfs volume path. More info: https://examples.k8s.io/volumes/glusterfs/README.md#create-a-pod≤
string
“
readOnly≈"∂readOnly here will force the Glusterfs volume to be mounted with read-only permissions. Defaults to false. More info: https://examples.k8s.io/volumes/glusterfs/README.md#create-a-pod≤	
boolean
ì
(io.k8s.api.core.v1.GlusterfsVolumeSourceÊ"ãRepresents a Glusterfs mount that lasts the lifetime of a pod. Glusterfs volumes do not support ownership management or SELinux relabeling.ö	endpointsöpath≤
object ∂
Y
	endpointsL"?endpoints is the endpoint name that details Glusterfs topology.≤
string
É
path{"npath is the Glusterfs volume path. More info: https://examples.k8s.io/volumes/glusterfs/README.md#create-a-pod≤
string
“
readOnly≈"∂readOnly here will force the Glusterfs volume to be mounted with read-only permissions. Defaults to false. More info: https://examples.k8s.io/volumes/glusterfs/README.md#create-a-pod≤	
boolean
˚
 io.k8s.api.core.v1.HTTPGetAction÷"=HTTPGetAction describes an action based on HTTP Get requests.öport≤
object Å
}
hostu"hHost name to connect to, defaults to the pod IP. You probably want to set "Host" in httpHeaders instead.≤
string
∑
httpHeadersß"CCustom headers to set in the request. HTTP allows repeated headers.≤
array∫/
-
+#/definitions/io.k8s.api.core.v1.HTTPHeader˙#
x-kubernetes-list-type	atomic

7
path/""Path to access on the HTTP server.≤
string
«
portæ
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"}Name or number of the port to access on the container. Number must be in the range 1 to 65535. Name must be an IANA_SVC_NAME.
o
protocolc"VProtocol selects the wire protocol for the probe connection. Nil defaults to HTTP/1.1.≤
string
R
schemeH";Scheme to use for connecting to the host. Defaults to HTTP.≤
string
¬
io.k8s.api.core.v1.HTTPHeader†">HTTPHeader describes a custom header to be used in HTTP probesönameövalue≤
object ¬
ë
nameà"{The header field name. This will be canonicalized upon output, so case-variant names will be understood as the same header.≤
string
,
value#"The header field value≤
string
—
io.k8s.api.core.v1.HostAlias∞"oHostAlias holds the mapping between IP and hostnames that will be injected as an entry in the pod's hosts file.öip≤
object ´
r
	hostnamese"#Hostnames for the above IP address.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

5
ip/""IP address of the host file entry.≤
string
≠
io.k8s.api.core.v1.HostIPè"<HostIP represents a single IP address allocated to the host.öip≤
object >
<
ip6")IP is the IP address assigned to the host≤
string
â
'io.k8s.api.core.v1.HostPathVolumeSource›"vRepresents a host path mapped into a pod. Host path volumes do not support ownership management or SELinux relabeling.öpath≤
object œ
≈
pathº"Æpath of the directory on the host. If the path is a symlink, it will follow the link to the real path. More info: https://kubernetes.io/docs/concepts/storage/volumes#hostpath≤
string
Ñ
type|"otype for HostPath Volume Defaults to "" More info: https://kubernetes.io/docs/concepts/storage/volumes#hostpath≤
string
±
.io.k8s.api.core.v1.ISCSIPersistentVolumeSource˛"ÆISCSIPersistentVolumeSource represents an ISCSI disk. ISCSI volumes can only be mounted as read/write once. ISCSI volumes support ownership management and SELinux relabeling.ötargetPortalöiqnölun≤
object £
p
chapAuthDiscovery["MchapAuthDiscovery defines whether support iSCSI Discovery CHAP authentication≤	
boolean
j
chapAuthSessionW"IchapAuthSession defines whether support iSCSI Session CHAP authentication≤	
boolean
√
fsType∏"™fsType is the filesystem type of the volume that you want to mount. Tip: Ensure that the filesystem type is supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://kubernetes.io/docs/concepts/storage/volumes#iscsi≤
string
È
initiatorName◊"…initiatorName is the custom iSCSI Initiator Name. If initiatorName is specified with iscsiInterface simultaneously, new iSCSI interface <target portal>:<volume name> will be created for the connection.≤
string
7
iqn0"#iqn is Target iSCSI Qualified Name.≤
string
~
iscsiInterfacel"_iscsiInterface is the interface Name that uses an iSCSI transport. Defaults to 'default' (tcp).≤
string
;
lun4int32"lun is iSCSI Target Lun number.≤	
integer
Ë
portals‹"ôportals is the iSCSI Target Portal List. The Portal is either an IP or ip_addr:port if the port is other than default (typically TCP ports 860 and 3260).≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

k
readOnly_"QreadOnly here will force the ReadOnly setting in VolumeMounts. Defaults to false.≤	
boolean
ã
	secretRef~
0#/definitions/io.k8s.api.core.v1.SecretReference"JsecretRef is the CHAP Secret for iSCSI target and initiator authentication
¥
targetPortal£"ïtargetPortal is iSCSI Target Portal. The Portal is either an IP or ip_addr:port if the port is other than default (typically TCP ports 860 and 3260).≤
string
ù
$io.k8s.api.core.v1.ISCSIVolumeSourceÙ"íRepresents an ISCSI disk. ISCSI volumes can only be mounted as read/write once. ISCSI volumes support ownership management and SELinux relabeling.ötargetPortalöiqnölun≤
object µ
p
chapAuthDiscovery["MchapAuthDiscovery defines whether support iSCSI Discovery CHAP authentication≤	
boolean
j
chapAuthSessionW"IchapAuthSession defines whether support iSCSI Session CHAP authentication≤	
boolean
√
fsType∏"™fsType is the filesystem type of the volume that you want to mount. Tip: Ensure that the filesystem type is supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://kubernetes.io/docs/concepts/storage/volumes#iscsi≤
string
È
initiatorName◊"…initiatorName is the custom iSCSI Initiator Name. If initiatorName is specified with iscsiInterface simultaneously, new iSCSI interface <target portal>:<volume name> will be created for the connection.≤
string
;
iqn4"'iqn is the target iSCSI Qualified Name.≤
string
~
iscsiInterfacel"_iscsiInterface is the interface Name that uses an iSCSI transport. Defaults to 'default' (tcp).≤
string
C
lun<int32"'lun represents iSCSI Target Lun number.≤	
integer
Ë
portals‹"ôportals is the iSCSI Target Portal List. The portal is either an IP or ip_addr:port if the port is other than default (typically TCP ports 860 and 3260).≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

k
readOnly_"QreadOnly here will force the ReadOnly setting in VolumeMounts. Defaults to false.≤	
boolean
ë
	secretRefÉ
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"JsecretRef is the CHAP Secret for iSCSI target and initiator authentication
¥
targetPortal£"ïtargetPortal is iSCSI Target Portal. The Portal is either an IP or ip_addr:port if the port is other than default (typically TCP ports 860 and 3260).≤
string
∫	
$io.k8s.api.core.v1.ImageVolumeSourceë	"5ImageVolumeSource represents a image volume resource.≤
object À
∫

pullPolicy´"ùPolicy for pulling OCI objects. Possible values are: Always: the kubelet always attempts to pull the reference. Container creation will fail If the pull fails. Never: the kubelet never pulls the reference and only uses a local image or artifact. Container creation will fail if the reference isn't present. IfNotPresent: the kubelet pulls if the reference isn't already present on disk. Container creation will fail if the reference isn't present and the pull fails. Defaults to Always if :latest tag is specified, or IfNotPresent otherwise.≤
string
ã
	reference˝"ÔRequired: Image or artifact reference to be used. Behaves in the same way as pod.spec.containers[*].image. Pull secrets will be assembled in the same way as for the container image by looking up node credentials, SA image pull secrets, and pod spec image pull secrets. More info: https://kubernetes.io/docs/concepts/containers/images This field is optional to allow higher level config management to default or override container images in workload controllers like Deployments and StatefulSets.≤
string
Â
$io.k8s.api.core.v1.ImageVolumeStatusº";ImageVolumeStatus represents the image-based volume status.öimageRef≤
object Â
‚
imageRef’"«ImageRef is the digest of the image used for this volume. It should have a value that's similar to the pod's status.containerStatuses[i].imageID. The ImageRef length should not exceed 256 characters.≤
string
î
io.k8s.api.core.v1.KeyToPathÛ",Maps a string key to a path within a volume.ökeyöpath≤
object ©
.
key'"key is the key to project.≤
string
√
mode∫int32"§mode is Optional: mode bits used to set permissions on this file. Must be an octal value between 0000 and 0777 or a decimal value between 0 and 511. YAML accepts both octal and decimal values, JSON requires decimal values for mode bits. If not specified, the volume defaultMode will be used. This might be in conflict with other options that affect the file mode, like fsGroup, and the result can be other mode bits set.≤	
integer
∑
pathÆ"†path is the relative path of the file to map the key to. May not be an absolute path. May not contain the path element '..'. May not start with the string '..'.≤
string
ˆ
userÌint64"◊user is Optional: The owner UID of the created file. If specified, the item-level user field takes precedence over defaultUser. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
Ú
io.k8s.api.core.v1.Lifecycle—"™Lifecycle describes actions that the management system should take in response to container lifecycle events. For the PostStart and PreStop lifecycle handlers, management of the container blocks until the action is complete, unless the container process fails, in which case the handler is aborted.≤
object ï
ä
	postStart¸
1#/definitions/io.k8s.api.core.v1.LifecycleHandler"∆PostStart is called immediately after a container is created. If the handler fails, the container is terminated and restarted according to its restart policy. Other management of the container blocks until the hook completes. More info: https://kubernetes.io/docs/concepts/containers/container-lifecycle-hooks/#container-hooks
É
preStop˜
1#/definitions/io.k8s.api.core.v1.LifecycleHandler"¡PreStop is called immediately before a container is terminated due to an API request or management event such as liveness/startup probe failure, preemption, resource contention, etc. The handler is not called if the container crashes or exits. The Pod's termination grace period countdown begins before the PreStop hook is executed. Regardless of the outcome of the handler, the container will eventually terminate within the Pod's termination grace period (unless delayed by finalizers). Other management of the container blocks until the hook completes or until the termination grace period is reached. More info: https://kubernetes.io/docs/concepts/containers/container-lifecycle-hooks/#container-hooks
ˇ

stopSignal"‚StopSignal defines which signal will be sent to a container when it is being stopped. If not specified, the default is defined by the container runtime in use. StopSignal can only be set for Pods with a non-empty .spec.os.name≤
string
≤
#io.k8s.api.core.v1.LifecycleHandlerä"òLifecycleHandler defines a specific action that should be taken in a lifecycle hook. One and only one of the fields, except TCPSocket must be specified.≤
object ‡
l
execd
+#/definitions/io.k8s.api.core.v1.ExecAction"5Exec specifies a command to execute in the container.
n
httpGetc
.#/definitions/io.k8s.api.core.v1.HTTPGetAction"1HTTPGet specifies an HTTP GET request to perform.
u
sleepl
,#/definitions/io.k8s.api.core.v1.SleepAction"<Sleep represents a duration that the container should sleep.
à
	tcpSocket˙
0#/definitions/io.k8s.api.core.v1.TCPSocketAction"≈Deprecated. TCPSocket is NOT supported as a LifecycleHandler and kept for backward compatibility. There is no validation of this field and lifecycle hooks will fail at runtime when it is specified.
∑
%io.k8s.api.core.v1.LinuxContainerUserç"KLinuxContainerUser represents user identity information in Linux containersöuidögid≤
object •
k
giddint64"OGID is the primary gid initially attached to the first process in the container≤	
integer
»
supplementalGroups±"gSupplementalGroups are the supplemental groups initially attached to the first process in the container≤
array∫
int64≤	
integer˙#
x-kubernetes-list-type	atomic

k
uiddint64"OUID is the primary uid initially attached to the first process in the container≤	
integer
°	
&io.k8s.api.core.v1.LoadBalancerIngressˆ"êLoadBalancerIngress represents the status of a load-balancer ingress point: traffic intended for the service should be sent to an ingress point.≤
object ‘
{
hostnameo"bHostname is set for load-balancer ingress points that are DNS based (typically AWS load-balancers)≤
string
{
ipu"hIP is set for load-balancer ingress points that are IP based (typically GCE or OpenStack load-balancers)≤
string
ı
ipModeÍ"‹IPMode specifies how the load-balancer IP behaves, and may only be specified when the ip field is specified. Setting this to "VIP" indicates that traffic is delivered to the node with the destination set to the load-balancer's IP and port. Setting this to "Proxy" indicates that traffic is delivered to the node or pod with the destination set to the node's IP and node port or the pod's IP and port. Service implementations may use this information to adjust traffic routing.≤
string
ﬂ
ports’"qPorts is a list of records of service ports If used, every port defined in the service should have an entry in it≤
array∫/
-
+#/definitions/io.k8s.api.core.v1.PortStatus˙#
x-kubernetes-list-type	atomic

ˇ
%io.k8s.api.core.v1.LoadBalancerStatus’"<LoadBalancerStatus represents the status of a load-balancer.≤
object à
Ö
ingress˘"ãIngress is a list containing ingress points for the load-balancer. Traffic intended for the service should be sent to these ingress points.≤
array∫8
6
4#/definitions/io.k8s.api.core.v1.LoadBalancerIngress˙#
x-kubernetes-list-type	atomic

â
'io.k8s.api.core.v1.LocalObjectReference›"sLocalObjectReference contains enough information to let you locate the referenced object inside the same namespace.≤
object ¥
±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string˙"
x-kubernetes-map-type	atomic

û
$io.k8s.api.core.v1.LocalVolumeSourceı"=Local represents directly-attached storage with node affinityöpath≤
object †
è
fsTypeÑ"ˆfsType is the filesystem type to mount. It applies only when the Path is a block device. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". The default value is to auto-select a filesystem if unspecified.≤
string
ã
pathÇ"upath of the full path to the volume on the node. It can be either a directory or block device (disk, partition, ...).≤
string
Œ
%io.k8s.api.core.v1.ModifyVolumeStatus§"SModifyVolumeStatus represents the status object of ControllerModifyVolume operationöstatus≤
object ∑
ñ
statusã"˝status is the status of the ControllerModifyVolume operation. It can be in any of following states:
 - Pending
   Pending indicates that the PersistentVolumeClaim cannot be modified due to unmet requirements, such as
   the specified VolumeAttributesClass not existing.
 - InProgress
   InProgress indicates that the volume is being modified.
 - Infeasible
  Infeasible indicates that the request has been rejected as invalid by the CSI driver. To
	  resolve the error, a valid VolumeAttributesClass needs to be specified.
Note: New statuses can be added in the future. Consumers should check for unknown statuses and fail appropriately.≤
string
õ
targetVolumeAttributesClassNamex"ktargetVolumeAttributesClassName is the name of the VolumeAttributesClass the PVC currently being reconciled≤
string
ß
"io.k8s.api.core.v1.NFSVolumeSourceÄ"ÄRepresents an NFS mount that lasts the lifetime of a pod. NFS volumes do not support ownership management or SELinux relabeling.öserveröpath≤
object ﬁ
Ä
pathx"kpath that is exported by the NFS server. More info: https://kubernetes.io/docs/concepts/storage/volumes#nfs≤
string
√
readOnly∂"ßreadOnly here will force the NFS export to be mounted with read-only permissions. Defaults to false. More info: https://kubernetes.io/docs/concepts/storage/volumes#nfs≤	
boolean
í
serverá"zserver is the hostname or IP address of the NFS server. More info: https://kubernetes.io/docs/concepts/storage/volumes#nfs≤
string
„
io.k8s.api.core.v1.Namespace¬"MNamespace provides a scope for Names. Use of multiple namespaces is optional.≤
object ê

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
÷
specÕ
.#/definitions/io.k8s.api.core.v1.NamespaceSpec"öSpec defines the behavior of the Namespace. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
‚
status◊
0#/definitions/io.k8s.api.core.v1.NamespaceStatus"¢Status describes the current status of a Namespace. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙Q
x-kubernetes-group-version-kind.,- group: ""
  kind: Namespace
  version: v1

‚
%io.k8s.api.core.v1.NamespaceCondition∏"=NamespaceCondition contains details about state of namespace.ötypeöstatus≤
object ⁄
ë
lastTransitionTime{
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"@Last time the condition transitioned from one status to another.
X
messageM"@Human-readable message indicating details about last transition.≤
string
^
reasonT"GUnique, one-word, CamelCase reason for the condition's last transition.≤
string
L
statusB"5Status of the condition, one of True, False, Unknown.≤
string
<
type4"'Type of namespace controller condition.≤
string
‚	
 io.k8s.api.core.v1.NamespaceListΩ	"&NamespaceList is a list of Namespaces.öitems≤
object ¶
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
‘
items "åItems is the list of Namespace objects in the list. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/namespaces/≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.Namespace
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙U
x-kubernetes-group-version-kind20- group: ""
  kind: NamespaceList
  version: v1


 io.k8s.api.core.v1.NamespaceSpecÀ"6NamespaceSpec describes the attributes on a Namespace.≤
object Ñ
Å

finalizersÚ"ØFinalizers is an opaque list of values that must be empty to permanently remove object from storage. More info: https://kubernetes.io/docs/tasks/administer-cluster/namespaces/≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

‡
"io.k8s.api.core.v1.NamespaceStatusπ"GNamespaceStatus is information about the current status of a Namespace.≤
object ·
¬

conditions≥"LRepresents the latest available observations of a namespace's current state.≤
array∫7
5
3#/definitions/io.k8s.api.core.v1.NamespaceCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

ô
phaseè"ÅPhase is the current lifecycle phase of the namespace. More info: https://kubernetes.io/docs/tasks/administer-cluster/namespaces/≤
string
Ù
io.k8s.api.core.v1.Nodeÿ"iNode is a worker node in Kubernetes. Each node will have a unique identifier in the cache (i.e. in etcd).≤
object è

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ø
spec∂
)#/definitions/io.k8s.api.core.v1.NodeSpec"àSpec defines the behavior of a node. https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
¯
statusÌ
+#/definitions/io.k8s.api.core.v1.NodeStatus"ΩMost recently observed status of the node. Populated by the system. Read-only. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙L
x-kubernetes-group-version-kind)'- group: ""
  kind: Node
  version: v1

˚
io.k8s.api.core.v1.NodeAddressÿ"8NodeAddress contains information for the node's address.ötypeöaddress≤
object 
)
address"The node address.≤
string
R
typeJ"=Node address type, one of Hostname, ExternalIP or InternalIP.≤
string
™

io.k8s.api.core.v1.NodeAffinityÜ
";Node affinity is a group of node affinity scheduling rules.≤
object ∫	
Ñ
/preferredDuringSchedulingIgnoredDuringExecution–"ﬁThe scheduler will prefer to schedule pods to nodes that satisfy the affinity expressions specified by this field, but it may choose a node that violates one or more of the expressions. The node that is most preferred is the one with the greatest sum of weights, i.e. for each node that meets all of the scheduling requirements (resource request, requiredDuringScheduling affinity expressions, etc.), compute a sum by iterating through the elements of this field and adding "weight" to the sum if the node matches the corresponding matchExpressions; the node(s) with the highest sum are the most preferred.≤
array∫<
:
8#/definitions/io.k8s.api.core.v1.PreferredSchedulingTerm˙#
x-kubernetes-list-type	atomic

∞
.requiredDuringSchedulingIgnoredDuringExecution˝
-#/definitions/io.k8s.api.core.v1.NodeSelector"ÀIf the affinity requirements specified by this field are not met at scheduling time, the pod will not be scheduled onto the node. If the affinity requirements specified by this field cease to be met at some point during pod execution (e.g. due to an update), the system may or may not try to eventually evict the pod from its node.
ï
1io.k8s.api.core.v1.NodeAllocatableMappedResourcesﬂ"VNodeAllocatableMappedResources describes mapped node allocatable resource allocations.önameöquantity≤
object Ê
J
nameB"5Name is the name of the resource (e.g., cpu, memory).≤
string
ó
quantityä
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity" Quantity is the total node allocatable resource capacity allocated for the claim. This claim's allocated devices is shared by all the containers referencing the claim. Kubelet adds this value to both requests and limits at the pod-level cgroup, and to limits at the container-level cgroup for each container referencing the claim.
µ
3io.k8s.api.core.v1.NodeAllocatableOverheadResources˝"SNodeAllocatableOverheadResources describes auxiliary overhead resource allocations.öname≤
object í
J
nameB"5Name is the name of the resource (e.g., cpu, memory).≤
string
¸
perContainerÎ
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity"´PerContainer is the variable overhead quantity applied for each container referencing the claim. The container references are recorded in `nodeAllocatableResourceClaimStatuses.containers`. The total overhead quantity allocated for the claim is computed as: Quantity = PerPod + (PerContainer * NumReferences) Kubelet accounts for this overhead in cgroups: - Pod-level cgroup (requests and limits): Kubelet adds PerPod + (PerContainer * NumReferences). - Container-level cgroup (limits only): Kubelet adds PerPod + PerContainer for each referencing container. This allows any single container to access the pod-level overhead, while the parent cgroup caps the total usage to account for PerPod exactly once. At least one of PerPod or PerContainer must be specified. Specifying neither is an invalid configuration.
ƒ
perPodπ
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity"˘PerPod is the flat overhead quantity allocated per pod. Adding to each container limit allows individual containers to utilize the overhead, while the parent pod-level cgroup limit caps the total usage at the pod boundary where the overhead is accounted for exactly once. At least one of PerPod or PerContainer must be specified. Specifying neither is an invalid configuration.
û
5io.k8s.api.core.v1.NodeAllocatableResourceClaimStatus‰
"hNodeAllocatableResourceClaimStatus describes the status of node allocatable resources allocated via DRA.öresourceClaimName≤
object ◊	
†

containersë"RContainers lists the names of all containers in this pod that reference the claim.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset

≈
mappingπ"≈Mapping contains allocations through devices mapped in the device spec's `nodeAllocatableResources[...].mapping` field. This is used by kubelet for pod level and container-level cgroup enforcement.≤
array∫C
A
?#/definitions/io.k8s.api.core.v1.NodeAllocatableMappedResources˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

 
overheadΩ"«Overhead contains allocations through devices mapped in the device spec's `nodeAllocatableResources[...].overhead` field. This is used by kubelet for pod level and container-level cgroup enforcement.≤
array∫E
C
A#/definitions/io.k8s.api.core.v1.NodeAllocatableOverheadResources˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

ú
resourceClaimNameÜ"yResourceClaimName is the resource claim referenced by the pod that resulted in this node allocatable resource allocation.≤
string
≤
 io.k8s.api.core.v1.NodeConditionç"8NodeCondition contains condition information for a node.ötypeöstatus≤
object ¥
Ä
lastHeartbeatTimek
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"0Last time we got an update on a given condition.
å
lastTransitionTimev
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time";Last time the condition transit from one status to another.
X
messageM"@Human readable message indicating details about last transition.≤
string
J
reason@"3(brief) reason for the condition's last transition.≤
string
L
statusB"5Status of the condition, one of True, False, Unknown.≤
string
,
type$"Type of node condition.≤
string
À
#io.k8s.api.core.v1.NodeConfigSource£"óNodeConfigSource specifies a source of node configuration. Exactly one subfield (excluding metadata) must be non-nil. This API is deprecated since 1.22≤
object {
y
	configMapl
:#/definitions/io.k8s.api.core.v1.ConfigMapNodeConfigSource".ConfigMap is a reference to a Node's ConfigMap
Ï
#io.k8s.api.core.v1.NodeConfigStatusƒ"WNodeConfigStatus describes the status of the config assigned by Node.Spec.ConfigSource.≤
object ‹
¡
active∂
1#/definitions/io.k8s.api.core.v1.NodeConfigSource"ÄActive reports the checkpointed config the node is actively using. Active will represent either the current version of the Assigned config, or the current LastKnownGood config, depending on whether attempting to use the Assigned config results in an error.
˘
assignedÏ
1#/definitions/io.k8s.api.core.v1.NodeConfigSource"∂Assigned reports the checkpointed config the node will try to use. When Node.Spec.ConfigSource is updated, the node checkpoints the associated config payload to local disk, along with a record indicating intended config. The node refers to this record to choose its config checkpoint, and reports this record in Assigned. Assigned only updates in the status after the record has been checkpointed to disk. When the Kubelet is restarted, it tries to make the Assigned config the Active config by loading and validating the checkpointed payload identified by Assigned.
†
errorñ"àError describes any problems reconciling the Spec.ConfigSource to the Active config. Errors may occur, for example, attempting to checkpoint Spec.ConfigSource to the local Assigned record, attempting to checkpoint the payload associated with Spec.ConfigSource, attempting to load or validate the Assigned config, etc. Errors may occur at different points while syncing config. Earlier errors (e.g. download or checkpointing errors) will not result in a rollback to LastKnownGood, and may resolve across Kubelet retries. Later errors (e.g. loading or validating a checkpointed config) will result in a rollback to LastKnownGood. In the latter case, it is usually possible to resolve the error by fixing the config assigned in Spec.ConfigSource. You can find additional information for debugging by searching the error message in the Kubelet log. Error is a human-readable description of the error state; machines can check whether or not Error is empty, but should not rely on the stability of the Error text across Kubelet versions.≤
string
ˆ
lastKnownGood‰
1#/definitions/io.k8s.api.core.v1.NodeConfigSource"ÆLastKnownGood reports the checkpointed config the node will fall back to when it encounters an error attempting to use the Assigned config. The Assigned config becomes the LastKnownGood config when the node determines that the Assigned config is stable and correct. This is currently implemented as a 10-minute soak period starting when the local record of Assigned config is updated. If the Assigned config is Active at the end of this period, it becomes the LastKnownGood. Note that if Spec.ConfigSource is reset to nil (use local defaults), the LastKnownGood is also immediately reset to nil, because the local default config is always assumed good. You should not make assumptions about the node's method of determining config stability and correctness, as this may change or become configurable in the future.

&io.k8s.api.core.v1.NodeDaemonEndpoints≈"FNodeDaemonEndpoints lists ports opened by daemons running on the Node.≤
object o
m
kubeletEndpointZ
/#/definitions/io.k8s.api.core.v1.DaemonEndpoint"'Endpoint on which Kubelet is listening.
ò
io.k8s.api.core.v1.NodeFeaturesÙ" NodeFeatures describes the set of features implemented by the CRI implementation. The features contained in the NodeFeatures should depend only on the cri implementation independent of runtime handlers.≤
object ò
ï
supplementalGroupsPolicyy"kSupplementalGroupsPolicy is set to true if the runtime supports SupplementalGroupsPolicy and ContainerUser.≤	
boolean
˙
io.k8s.api.core.v1.NodeList⁄"ONodeList is the whole list of all Nodes which have been registered with master.öitems≤
object ü
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
N
itemsE"List of nodes≤
array∫)
'
%#/definitions/io.k8s.api.core.v1.Node
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙P
x-kubernetes-group-version-kind-+- group: ""
  kind: NodeList
  version: v1

˙
*io.k8s.api.core.v1.NodePodPreemptionPolicyÀ"cNodePodPreemptionPolicy defines the node-level policies governing preemption for pods on this node.≤
object ◊
‘
disableResizePreemption∏"¯DisableResizePreemption lists the owners (e.g., autoscalers, operators, administrators) that have requested to disable scheduler and Kubelet preemption for in-place pod resize on this node. If this list is non-empty, resize-induced preemption is disabled on this node. This is an alpha field and requires enabling the InPlacePodVerticalScalingSchedulerPreemption feature gate.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset

©
%io.k8s.api.core.v1.NodeRuntimeHandlerˇ";NodeRuntimeHandler is a set of runtime handler information.≤
object ≥
^
featuresR
;#/definitions/io.k8s.api.core.v1.NodeRuntimeHandlerFeatures"Supported features.
Q
nameI"<Runtime handler name. Empty for the default runtime handler.≤
string
®
-io.k8s.api.core.v1.NodeRuntimeHandlerFeaturesˆ"SNodeRuntimeHandlerFeatures is a set of features implemented by the runtime handler.≤
object í
à
recursiveReadOnlyMountsm"_RecursiveReadOnlyMounts is set to true if the runtime handler supports RecursiveReadOnlyMounts.≤	
boolean
Ñ
userNamespacesr"dUserNamespaces is set to true if the runtime handler supports UserNamespaces, including for volumes.≤	
boolean
Í
io.k8s.api.core.v1.NodeSelector∆"ºA node selector represents the union of the results of one or more label queries over a set of nodes; that is, it represents the OR of the selectors represented by the node selector terms.önodeSelectorTerms≤
object ø
º
nodeSelectorTerms¶"<Required. A list of node selector terms. The terms are ORed.≤
array∫5
3
1#/definitions/io.k8s.api.core.v1.NodeSelectorTerm˙#
x-kubernetes-list-type	atomic
˙"
x-kubernetes-map-type	atomic

æ
*io.k8s.api.core.v1.NodeSelectorRequirementè"wA node selector requirement is a selector that contains values, a key, and an operator that relates the key and values.ökeyöoperator≤
object ˆ
?
key8"+The label key that the selector applies to.≤
string
é
operatorÅ"tRepresents a key's relationship to a set of values. Valid operators are In, NotIn, Exists, DoesNotExist. Gt, and Lt.≤
string
°
valuesñ"”An array of string values. If the operator is In or NotIn, the values array must be non-empty. If the operator is Exists or DoesNotExist, the values array must be empty. If the operator is Gt or Lt, the values array must have a single element, which will be interpreted as an integer. This array is replaced during a strategic merge patch.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

˝
#io.k8s.api.core.v1.NodeSelectorTerm’"•A null or empty node selector term matches no objects. The requirements of them are ANDed. The TopologySelectorTerm type implements a subset of the NodeSelectorTerm.≤
object ˘
º
matchExpressionsß"6A list of node selector requirements by node's labels.≤
array∫<
:
8#/definitions/io.k8s.api.core.v1.NodeSelectorRequirement˙#
x-kubernetes-list-type	atomic

∑
matchFieldsß"6A list of node selector requirements by node's fields.≤
array∫<
:
8#/definitions/io.k8s.api.core.v1.NodeSelectorRequirement˙#
x-kubernetes-list-type	atomic
˙"
x-kubernetes-map-type	atomic


io.k8s.api.core.v1.NodeSpec–">NodeSpec describes the attributes that a node is created with.≤
object Å
”
configSource¬
1#/definitions/io.k8s.api.core.v1.NodeConfigSource"åDeprecated: Previously used to specify the source of the node's configuration for the DynamicKubeletConfig feature. This feature is removed.
Ü

externalIDx"kDeprecated. Not all kubelets will set this field. Remove field after 1.13. see: https://issues.k8s.io/61966≤
string
Q
podCIDRF"9PodCIDR represents the pod IP range assigned to the node.≤
string
œ
podCIDRs¬"ÿpodCIDRs represents the IP ranges assigned to the node for usage by Pods on that node. If this field is specified, the 0th entry must match the podCIDR field. It may contain at most 1 value for each of IPv4 and IPv6.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset
˙'
x-kubernetes-patch-strategymerge

ò
podPreemptionPolicyÄ
8#/definitions/io.k8s.api.core.v1.NodePodPreemptionPolicy"√PodPreemptionPolicy controls the node-level preemption behaviors for pods on this node. This is an alpha field and requires enabling the InPlacePodVerticalScalingSchedulerPreemption feature gate.
Å

providerIDs"fID of the node assigned by the cloud provider in the format: <ProviderName>://<ProviderSpecificNodeID>≤
string
â
taints" If specified, the node's taints.≤
array∫*
(
&#/definitions/io.k8s.api.core.v1.Taint˙#
x-kubernetes-list-type	atomic

œ
unschedulableΩ"ÆUnschedulable controls node schedulability of new pods. By default, node is schedulable. More info: https://kubernetes.io/docs/concepts/nodes/node/#manual-node-administration≤	
boolean
„
io.k8s.api.core.v1.NodeStatus¡"=NodeStatus is information about the current status of a node.≤
object Û
˛
	addresses"èList of addresses reachable to the node. Queried from cloud provider, if available. More info: https://kubernetes.io/docs/reference/node/node-status/#addresses Note: This field is declared as mergeable, but the merge key is not sufficiently unique, which can cause data corruption when it is merged. Callers should instead use a full-replacement patch. See https://pr.k8s.io/79391 for an example. Consumers should assume that addresses can change during the lifetime of a Node. However, there are some exceptions where this may not be possible, such as Pods that inherit a Node's address in its own status or consumers of the downward API (status.hostIP).≤
array∫0
.
,#/definitions/io.k8s.api.core.v1.NodeAddress˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

∆
allocatable∂"gAllocatable represents the resources of a node that are available for scheduling. Defaults to Capacity.™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
Ÿ
capacityÃ"}Capacity represents the total resources of a node. More info: https://kubernetes.io/docs/reference/node/node-status/#capacity™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
˘

conditionsÍ"áConditions is an array of current observed node conditions. More info: https://kubernetes.io/docs/reference/node/node-status/#condition≤
array∫2
0
.#/definitions/io.k8s.api.core.v1.NodeCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

ë
configÜ
1#/definitions/io.k8s.api.core.v1.NodeConfigStatus"QStatus of the config assigned to the node via the dynamic Kubelet config feature.
t
daemonEndpointsa
4#/definitions/io.k8s.api.core.v1.NodeDaemonEndpoints")Endpoints of daemons running on the Node.
∑
declaredFeatures¢"`DeclaredFeatures represents the features related to feature gates that are declared by the node.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ä
features~
-#/definitions/io.k8s.api.core.v1.NodeFeatures"MFeatures describes the set of features implemented by the CRI implementation.
ò
imagesç"%List of container images on this node≤
array∫3
1
/#/definitions/io.k8s.api.core.v1.ContainerImage˙#
x-kubernetes-list-type	atomic

∂
nodeInfo©
/#/definitions/io.k8s.api.core.v1.NodeSystemInfo"vSet of ids/uuids to uniquely identify the node. More info: https://kubernetes.io/docs/reference/node/node-status/#info
Õ
phase√"µNodePhase is the recently observed lifecycle phase of the node. More info: https://kubernetes.io/docs/concepts/nodes/node/#phase The field is never populated, and now is deprecated.≤
string
ü
runtimeHandlersã"The available runtime handlers.≤
array∫7
5
3#/definitions/io.k8s.api.core.v1.NodeRuntimeHandler˙#
x-kubernetes-list-type	atomic

™
volumesAttachedñ".List of volumes that are attached to the node.≤
array∫3
1
/#/definitions/io.k8s.api.core.v1.AttachedVolume˙#
x-kubernetes-list-type	atomic

ä
volumesInUsez"8List of attachable volumes in use (mounted) by the node.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

∞
!io.k8s.api.core.v1.NodeSwapStatusä"2NodeSwapStatus represents swap memory information.≤
object H
F
capacity:int64"%Total amount of swap memory in bytes.≤	
integer
˝
!io.k8s.api.core.v1.NodeSystemInfo◊"CNodeSystemInfo is a set of ids/uuids to uniquely identify the node.ö	machineIDö
systemUUIDöbootIDökernelVersionöosImageöcontainerRuntimeVersionökubeletVersionökubeProxyVersionöoperatingSystemöarchitecture≤
object Ë

B
architecture2"%The Architecture reported by the node≤
string
4
bootID*"Boot ID reported by the node.≤
string
ã
containerRuntimeVersionp"cContainerRuntime Version reported by the node through runtime remote API (e.g. containerd://1.4.2).≤
string
n
kernelVersion]"PKernel Version reported by the node from 'uname -r' (e.g. 3.16.0-0.bpo.4-amd64).≤
string
T
kubeProxyVersion@"3Deprecated: KubeProxy Version reported by the node.≤
string
D
kubeletVersion2"%Kubelet Version reported by the node.≤
string
ﬂ
	machineID—"√MachineID reported by the node. For unique machine identification in the cluster this field is preferred. Learn more from man(5) machine-id: http://man7.org/linux/man-pages/man5/machine-id.5.html≤
string
I
operatingSystem6")The Operating System reported by the node≤
string
n
osImagec"VOS Image reported by the node from /etc/os-release (e.g. Debian GNU/Linux 7 (wheezy)).≤
string
X
runningInUserNamespace>"0Whether the node is running in a user namespace.≤	
boolean
Z
swapR
/#/definitions/io.k8s.api.core.v1.NodeSwapStatus"Swap Info reported by the node.
˛

systemUUIDÔ"·SystemUUID reported by the node. For unique machine identification MachineID is preferred. This field is specific to Red Hat hosts https://access.redhat.com/documentation/en-us/red_hat_subscription_management/1/html/rhsm/uuid≤
string
Î
&io.k8s.api.core.v1.ObjectFieldSelector¿"?ObjectFieldSelector selects an APIVersioned field of an object.ö	fieldPath≤
object ø
h

apiVersionZ"MVersion of the schema the FieldPath is written in terms of, defaults to "v1".≤
string
S
	fieldPathF"9Path of the field to select in the specified API version.≤
string˙"
x-kubernetes-map-type	atomic

È
"io.k8s.api.core.v1.ObjectReference¬"]ObjectReference contains enough information to let you inspect or modify the referred object.≤
object Ø
7

apiVersion)"API version of the referent.≤
string
‘
	fieldPath∆"∏If referring to a piece of an object instead of an entire object, this string should contain a valid JSON/Go field access statement, such as desiredState.manifest.containers[2]. For example, if the object reference is to a container within a pod, this would take on a value like: "spec.containers{name}" (where "name" refers to the name of the container that triggered the event) or if no container name is specified "spec.containers[2]" (container with index 2 in this pod). This syntax is chosen only to have some well-defined way of referencing a part of an object.≤
string
ó
kindé"ÄKind of the referent. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
Ñ
name|"oName of the referent. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
é
	namespaceÄ"sNamespace of the referent. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/namespaces/≤
string
Ê
resourceVersion“"ƒSpecific resourceVersion to which this reference is made, if any. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#concurrency-control-and-consistency≤
string
Å
uidz"mUID of the referent. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#uids≤
string˙"
x-kubernetes-map-type	atomic

ª
#io.k8s.api.core.v1.PersistentVolumeì"±PersistentVolume (PV) is a storage resource provisioned by an administrator. It is analogous to a node. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes≤
object ı

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ä
specÅ
5#/definitions/io.k8s.api.core.v1.PersistentVolumeSpec"«spec defines a specification of a persistent volume owned by the cluster. Provisioned by an administrator. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#persistent-volumes
ì
statusà
7#/definitions/io.k8s.api.core.v1.PersistentVolumeStatus"Ãstatus represents the current information/status for the persistent volume. Populated by the system. Read-only. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#persistent-volumes˙X
x-kubernetes-group-version-kind53- group: ""
  kind: PersistentVolume
  version: v1

¬
(io.k8s.api.core.v1.PersistentVolumeClaimï"NPersistentVolumeClaim is a user's request for and claim to a persistent volume≤
object ÷

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
¯
specÔ
:#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimSpec"∞spec defines the desired characteristics of a volume requested by a pod author. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#persistentvolumeclaims
Ü
status˚
<#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimStatus"∫status represents the current information/status of a persistent volume claim. Read-only. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#persistentvolumeclaims˙]
x-kubernetes-group-version-kind:8- group: ""
  kind: PersistentVolumeClaim
  version: v1

“

1io.k8s.api.core.v1.PersistentVolumeClaimConditionú
"BPersistentVolumeClaimCondition contains details about state of pvcötypeöstatus≤
object π	
~
lastProbeTimem
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"2lastProbeTime is the time we probed the condition.
ß
lastTransitionTimeê
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"UlastTransitionTime is the time the condition transitioned from one status to another.
g
message\"Omessage is the human-readable message indicating details about last transition.≤
string

reasonÂ"◊reason is a unique, this should be a short, machine understandable string that gives the reason for condition's last transition. If it reports "Resizing" that means the underlying persistent volume is being resized.≤
string
ò
statusç"ˇStatus is the status of the condition. Can be True, False, Unknown. More info: https://kubernetes.io/docs/reference/kubernetes-api/config-and-storage-resources/persistent-volume-claim-v1/#:~:text=state%20of%20pvc-,conditions.status,-(string)%2C%20required≤
string
ï
typeå"˛Type is the type of the condition. More info: https://kubernetes.io/docs/reference/kubernetes-api/config-and-storage-resources/persistent-volume-claim-v1/#:~:text=set%20to%20%27ResizeStarted%27.-,PersistentVolumeClaimCondition,-contains%20details%20about≤
string
§

,io.k8s.api.core.v1.PersistentVolumeClaimListÛ	"CPersistentVolumeClaimList is a list of PersistentVolumeClaim items.öitems≤
object ≥
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
·
items◊"çitems is a list of persistent volume claims. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#persistentvolumeclaims≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.PersistentVolumeClaim
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙a
x-kubernetes-group-version-kind><- group: ""
  kind: PersistentVolumeClaimList
  version: v1

†#
,io.k8s.api.core.v1.PersistentVolumeClaimSpecÔ""ÅPersistentVolumeClaimSpec describes the common attributes of storage devices and allows a Source for provider-specific attributes≤
object ‹!
Ò
accessModes·"ûaccessModes contains the desired access modes the volume should have. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#access-modes-1≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

à

dataSource˘
:#/definitions/io.k8s.api.core.v1.TypedLocalObjectReference"∫dataSource field can be used to specify either: * An existing VolumeSnapshot object (snapshot.storage.k8s.io/VolumeSnapshot) * An existing PVC (PersistentVolumeClaim) If the provisioner or an external controller can support the specified data source, it will create a new volume based on the contents of the specified data source. dataSource contents will be copied to dataSourceRef, and dataSourceRef contents will be copied to dataSource when dataSourceRef.namespace is not specified. If the namespace is specified, then dataSourceRef will not be copied to dataSource.
Ô
dataSourceRef›
5#/definitions/io.k8s.api.core.v1.TypedObjectReference"£dataSourceRef specifies the object from which to populate the volume with data, if a non-empty volume is desired. This may be any object from a non-empty API group (non core object) or a PersistentVolumeClaim object. When this field is specified, volume binding will only succeed if the type of the specified object matches some installed volume populator or dynamic provisioner. This field will replace the functionality of the dataSource field and as such if both fields are non-empty, they must have the same value. For backwards compatibility, when namespace isn't specified in dataSourceRef, both fields (dataSource and dataSourceRef) will be set to the same value automatically if one of them is empty and the other is non-empty. When namespace is specified in dataSourceRef, dataSource isn't set to the same value and must be empty. There are three important differences between dataSource and dataSourceRef: * While dataSource only allows two specific types of objects, dataSourceRef
  allows any non-core object, as well as PersistentVolumeClaim objects.
* While dataSource ignores disallowed values (dropping them), dataSourceRef
  preserves all values, and generates an error if a disallowed value is
  specified.
* While dataSource only allows local objects, dataSourceRef allows objects
  in any namespaces.
(Alpha) Using the namespace field of dataSourceRef requires the CrossNamespaceVolumeDataSource feature gate to be enabled.
å
	resources˛
;#/definitions/io.k8s.api.core.v1.VolumeResourceRequirements"æresources represents the minimum resources the volume should have. Users are allowed to specify resource requirements that are lower than previous value but must still be higher than capacity recorded in the status field of the claim. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#resources
ê
selectorÉ
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"?selector is a label query over volumes to consider for binding.
º
storageClassNameß"ôstorageClassName is the name of the StorageClass required by the claim. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#class-1≤
string
˚
volumeAttributesClassName›"œvolumeAttributesClassName may be used to set the VolumeAttributesClass used by this claim. If specified, the CSI driver will create or update the volume with the attributes defined in the corresponding VolumeAttributesClass. This has a different purpose than storageClassName, it can be changed after the claim is created. An empty string or nil value indicates that no VolumeAttributesClass will be applied to the claim. If the claim enters an Infeasible error state, this field can be reset to its previous value (including nil) to cancel the modification. If the resource referred to by volumeAttributesClass does not exist, this PersistentVolumeClaim will be set to a Pending state, as reflected by the modifyVolumeStatus field, until such as a resource exists. More info: https://kubernetes.io/docs/concepts/storage/volume-attributes-classes/≤
string
ù

volumeModeé"ÄvolumeMode defines what type of volume is required by the claim. Value of Filesystem is implied when not included in claim spec.≤
string
j

volumeName\"OvolumeName is the binding reference to the PersistentVolume backing this claim.≤
string
◊(
.io.k8s.api.core.v1.PersistentVolumeClaimStatus§("OPersistentVolumeClaimStatus is the current status of a persistent volume claim.≤
object ƒ'
¯
accessModesË"•accessModes contains the actual access modes the volume backing the PVC has. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#access-modes-1≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

∫
allocatedResourceStatusesú"◊allocatedResourceStatuses stores status of resource being resized for the given PVC. Key names follow standard Kubernetes label syntax. Valid values are either:
	* Un-prefixed keys:
		- storage - the capacity of the volume.
	* Custom resources must use implementation-defined prefixed names such as "example.com/my-custom-resource"
Apart from above values - keys that are unprefixed or have kubernetes.io prefix are considered reserved and hence may not be used.

ClaimResourceStatus can be in any of following states:
	- ControllerResizeInProgress:
		State set when resize controller starts resizing the volume in control-plane.
	- ControllerResizeFailed:
		State set when resize has failed in resize controller with a terminal error.
	- NodeResizePending:
		State set when resize controller has finished resizing the volume but further resizing of
		volume is needed on the node.
	- NodeResizeInProgress:
		State set when kubelet starts resizing the volume.
	- NodeResizeFailed:
		State set when resizing has failed in kubelet with a terminal error. Transient errors don't set
		NodeResizeFailed.
For example: if expanding a PVC for more capacity - this field can be one of the following states:
	- pvc.status.allocatedResourceStatus['storage'] = "ControllerResizeInProgress"
     - pvc.status.allocatedResourceStatus['storage'] = "ControllerResizeFailed"
     - pvc.status.allocatedResourceStatus['storage'] = "NodeResizePending"
     - pvc.status.allocatedResourceStatus['storage'] = "NodeResizeInProgress"
     - pvc.status.allocatedResourceStatus['storage'] = "NodeResizeFailed"
When this field is not set, it means that no resize operation is in progress for the given PVC.

A controller that receives PVC update with previously unknown resourceName or ClaimResourceStatus should ignore the update for the purpose it was designed. For example - a controller that only is responsible for resizing capacity of the volume, should ignore PVC updates that change other valid resources associated with PVC.™
≤
string≤
object˙$
x-kubernetes-map-type	granular

‡

allocatedResources…
"˘	allocatedResources tracks the resources allocated to a PVC including its capacity. Key names follow standard Kubernetes label syntax. Valid values are either:
	* Un-prefixed keys:
		- storage - the capacity of the volume.
	* Custom resources must use implementation-defined prefixed names such as "example.com/my-custom-resource"
Apart from above values - keys that are unprefixed or have kubernetes.io prefix are considered reserved and hence may not be used.

Capacity reported here may be larger than the actual capacity when a volume expansion operation is requested. For storage quota, the larger value from allocatedResources and PVC.spec.resources is used. If allocatedResources is not set, PVC.spec.resources alone is used for quota calculation. If a volume expansion capacity request is lowered, allocatedResources is only lowered if there are no expansion operations in progress and if the actual volume capacity is equal or lower than the requested capacity.

A controller that receives PVC update with previously unknown resourceName should ignore the update for the purpose it was designed. For example - a controller that only is responsible for resizing capacity of the volume, should ignore PVC updates that change other valid resources associated with PVC.™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
û
capacityë"Bcapacity represents the actual resources of the underlying volume.™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
°

conditionsí"ûconditions is the current Condition of persistent volume claim. If underlying persistent volume is being resized then the Condition will be set to 'Resizing'.≤
array∫C
A
?#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

È
 currentVolumeAttributesClassNameƒ"∂currentVolumeAttributesClassName is the current name of the VolumeAttributesClass the PVC is using. When unset, there is no VolumeAttributeClass applied to this PersistentVolumeClaim≤
string
≥
healthStatus¢
3#/definitions/io.k8s.api.core.v1.VolumeHealthStatus"khealthStatus contains the latest controller-reported health information for the volume bound to this claim.
Î
modifyVolumeStatus‘
3#/definitions/io.k8s.api.core.v1.ModifyVolumeStatus"úModifyVolumeStatus represents the status object of ControllerModifyVolume operation. When this is unset, there is no ModifyVolume operation being attempted.
R
phaseI"<phase represents the current phase of PersistentVolumeClaim.≤
string
√
0io.k8s.api.core.v1.PersistentVolumeClaimTemplateé"sPersistentVolumeClaimTemplate is used to produce PersistentVolumeClaim objects as part of an EphemeralVolumeSource.öspec≤
object É
Ë
metadata€
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ôMay contain labels and annotations that will be copied into the PVC when creating it. No other fields are allowed and will be rejected during validation.
ï
specå
:#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimSpec"ÕThe specification for the PersistentVolumeClaim. The entire content is copied unchanged into the PVC that gets created from this template. The same fields as in a PersistentVolumeClaim are also valid here.
Ω
4io.k8s.api.core.v1.PersistentVolumeClaimVolumeSourceÑ"ûPersistentVolumeClaimVolumeSource references the user's PVC in the same namespace. This volume finds the bound PV and mounts that volume for the pod. A PersistentVolumeClaimVolumeSource is, essentially, a wrapper around another type of volume that is owned by someone else (the system).ö	claimName≤
object »
·
	claimName”"≈claimName is the name of a PersistentVolumeClaim in the same namespace as the pod using this volume. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#persistentvolumeclaims≤
string
b
readOnlyV"HreadOnly Will force the ReadOnly setting in VolumeMounts. Default false.≤	
boolean
Ì	
'io.k8s.api.core.v1.PersistentVolumeList¡	"9PersistentVolumeList is a list of PersistentVolume items.öitems≤
object ê
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
æ
items¥"pitems is a list of persistent volumes. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes≤
array∫5
3
1#/definitions/io.k8s.api.core.v1.PersistentVolume
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙\
x-kubernetes-group-version-kind97- group: ""
  kind: PersistentVolumeList
  version: v1

∑I
'io.k8s.api.core.v1.PersistentVolumeSpecãI"APersistentVolumeSpec is the specification of a persistent volume.≤
object πH
‚
accessModes“"èaccessModes contains all ways the volume can be mounted. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#access-modes≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

Ã
awsElasticBlockStore≥
A#/definitions/io.k8s.api.core.v1.AWSElasticBlockStoreVolumeSource"ÌawsElasticBlockStore represents an AWS Disk resource that is attached to a kubelet's host machine and then exposed to the pod. Deprecated: AWSElasticBlockStore is deprecated. All operations for the in-tree awsElasticBlockStore type are redirected to the ebs.csi.aws.com CSI driver. More info: https://kubernetes.io/docs/concepts/storage/volumes#awselasticblockstore
•
	azureDiskó
6#/definitions/io.k8s.api.core.v1.AzureDiskVolumeSource"‹azureDisk represents an Azure Data Disk mount on the host and bind mount to the pod. Deprecated: AzureDisk is deprecated. All operations for the in-tree azureDisk type are redirected to the disk.csi.azure.com CSI driver.
≤
	azureFile§
@#/definitions/io.k8s.api.core.v1.AzureFilePersistentVolumeSource"ﬂazureFile represents an Azure File Service mount on the host and bind mount to the pod. Deprecated: AzureFile is deprecated. All operations for the in-tree azureFile type are redirected to the file.csi.azure.com CSI driver.
˛
capacityÒ"°capacity is the description of the persistent volume's resources and capacity. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#capacity™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
Ì
cephfs‚
=#/definitions/io.k8s.api.core.v1.CephFSPersistentVolumeSource"†cephFS represents a Ceph FS mount on the host that shares a pod's lifetime. Deprecated: CephFS is deprecated and the in-tree cephfs type is no longer supported.
‚
cinder◊
=#/definitions/io.k8s.api.core.v1.CinderPersistentVolumeSource"ïcinder represents a cinder volume attached and mounted on kubelets host machine. Deprecated: Cinder is deprecated. All operations for the in-tree cinder type are redirected to the cinder.csi.openstack.org CSI driver. More info: https://examples.k8s.io/mysql-cinder-pd/README.md
˝
claimRef
0#/definitions/io.k8s.api.core.v1.ObjectReference"îclaimRef is part of a bi-directional binding between PersistentVolume and PersistentVolumeClaim. Expected to be non-nil when bound. claim.VolumeName is the authoritative bind between PV and PVC. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#binding˙$
x-kubernetes-map-type	granular

Ü
csi
:#/definitions/io.k8s.api.core.v1.CSIPersistentVolumeSource"Acsi represents storage that is handled by an external CSI driver.
™
fc£
/#/definitions/io.k8s.api.core.v1.FCVolumeSource"pfc represents a Fibre Channel resource that is attached to a kubelet's host machine and then exposed to the pod.
Å

flexVolumeÚ
;#/definitions/io.k8s.api.core.v1.FlexPersistentVolumeSource"≤flexVolume represents a generic volume resource that is provisioned/attached using an exec based plugin. Deprecated: FlexVolume is deprecated. Consider using a CSIDriver instead.
≈
flockerπ
4#/definitions/io.k8s.api.core.v1.FlockerVolumeSource"Äflocker represents a Flocker volume attached to a kubelet's host machine and exposed to the pod for its usage. This depends on the Flocker control service being running. Deprecated: Flocker is deprecated and the in-tree flocker type is no longer supported.
ÿ
gcePersistentDisk¬
>#/definitions/io.k8s.api.core.v1.GCEPersistentDiskVolumeSource"ˇgcePersistentDisk represents a GCE Disk resource that is attached to a kubelet's host machine and then exposed to the pod. Provisioned by an admin. Deprecated: GCEPersistentDisk is deprecated. All operations for the in-tree gcePersistentDisk type are redirected to the pd.csi.storage.gke.io CSI driver. More info: https://kubernetes.io/docs/concepts/storage/volumes#gcepersistentdisk
‡
	glusterfs“
@#/definitions/io.k8s.api.core.v1.GlusterfsPersistentVolumeSource"çglusterfs represents a Glusterfs volume that is attached to a host and exposed to the pod. Provisioned by an admin. Deprecated: Glusterfs is deprecated and the in-tree glusterfs type is no longer supported. More info: https://examples.k8s.io/volumes/glusterfs/README.md
ı
hostPathË
5#/definitions/io.k8s.api.core.v1.HostPathVolumeSource"ÆhostPath represents a directory on the host. Provisioned by a developer or tester. This is useful for single-node development and testing only! On-host storage is not supported in any way and WILL NOT WORK in a multi-node cluster. More info: https://kubernetes.io/docs/concepts/storage/volumes#hostpath
’
iscsiÀ
<#/definitions/io.k8s.api.core.v1.ISCSIPersistentVolumeSource"äiscsi represents an ISCSI Disk resource that is attached to a kubelet's host machine and then exposed to the pod. Provisioned by an admin.
|
locals
2#/definitions/io.k8s.api.core.v1.LocalVolumeSource"=local represents directly-attached storage with node affinity
¶
mountOptionsï"“mountOptions is the list of mount options, e.g. ["ro", "soft"]. Not validated - mount will simply fail if one is invalid. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes/#mount-options≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

¡
nfsπ
0#/definitions/io.k8s.api.core.v1.NFSVolumeSource"Ñnfs represents an NFS mount on the host. Provisioned by an admin. More info: https://kubernetes.io/docs/concepts/storage/volumes#nfs
¨
nodeAffinityõ
3#/definitions/io.k8s.api.core.v1.VolumeNodeAffinity"„nodeAffinity defines constraints that limit what nodes this volume can be accessed from. This field influences the scheduling of pods that use this volume. This field is mutable if MutablePVNodeAffinity feature gate is enabled.
‚
persistentVolumeReclaimPolicy¿"≤persistentVolumeReclaimPolicy defines what happens to a persistent volume when released from its claim. Valid options are Retain (default for manually created PersistentVolumes), Delete (default for dynamically provisioned PersistentVolumes), and Recycle (deprecated). Recycle must be supported by the volume plugin underlying this PersistentVolume. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#reclaiming≤
string
¡
photonPersistentDisk®
A#/definitions/io.k8s.api.core.v1.PhotonPersistentDiskVolumeSource"‚photonPersistentDisk represents a PhotonController persistent disk attached and mounted on kubelets host machine. Deprecated: PhotonPersistentDisk is deprecated and the in-tree photonPersistentDisk type is no longer supported.
∑
portworxVolume§
5#/definitions/io.k8s.api.core.v1.PortworxVolumeSource"ÍportworxVolume represents a portworx volume attached and mounted on kubelets host machine. Deprecated: PortworxVolume is deprecated. All operations for the in-tree portworxVolume type are redirected to the pxd.portworx.com CSI driver.
Ë
quobyte‹
4#/definitions/io.k8s.api.core.v1.QuobyteVolumeSource"£quobyte represents a Quobyte mount on the host that shares a pod's lifetime. Deprecated: Quobyte is deprecated and the in-tree quobyte type is no longer supported.
¢
rbdö
:#/definitions/io.k8s.api.core.v1.RBDPersistentVolumeSource"€rbd represents a Rados Block Device mount on the host that shares a pod's lifetime. Deprecated: RBD is deprecated and the in-tree rbd type is no longer supported. More info: https://examples.k8s.io/volumes/rbd/README.md
˛
scaleIOÚ
>#/definitions/io.k8s.api.core.v1.ScaleIOPersistentVolumeSource"ØscaleIO represents a ScaleIO persistent volume attached and mounted on Kubernetes nodes. Deprecated: ScaleIO is deprecated and the in-tree scaleIO type is no longer supported.
¿
storageClassName´"ùstorageClassName is the name of StorageClass to which this persistent volume belongs. Empty value means that this volume does not belong to any StorageClass.≤
string
›
	storageosœ
@#/definitions/io.k8s.api.core.v1.StorageOSPersistentVolumeSource"ästorageOS represents a StorageOS volume that is attached to the kubelet's host machine and mounted into the pod. Deprecated: StorageOS is deprecated and the in-tree storageos type is no longer supported. More info: https://examples.k8s.io/volumes/storageos/README.md
˝
volumeAttributesClassNameﬂ"—Name of VolumeAttributesClass to which this persistent volume belongs. Empty value is not allowed. When this field is not set, it indicates that this volume does not belong to any VolumeAttributesClass. This field is mutable and can be changed by the CSI driver after a volume has been updated successfully to a new class. For an unbound PersistentVolume, the volumeAttributesClassName will be matched with unbound PersistentVolumeClaims during the binding process.≤
string
…

volumeMode∫"¨volumeMode defines if a volume is intended to be used with a formatted filesystem or to remain in raw block state. Value of Filesystem is implied when not included in spec.≤
string
¬
vsphereVolume∞
?#/definitions/io.k8s.api.core.v1.VsphereVirtualDiskVolumeSource"ÏvsphereVolume represents a vSphere volume attached and mounted on kubelets host machine. Deprecated: VsphereVolume is deprecated. All operations for the in-tree vsphereVolume type are redirected to the csi.vsphere.vmware.com CSI driver.
∆
)io.k8s.api.core.v1.PersistentVolumeStatusò"DPersistentVolumeStatus is the current status of a persistent volume.≤
object √
ı
lastPhaseTransitionTimeŸ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"ùlastPhaseTransitionTime is the time the phase transitioned from one to another and automatically resets to current time everytime a volume phase transitions.
u
messagej"]message is a human-readable message indicating details about why the volume is in this state.≤
string
ª
phase±"£phase indicates if a volume is available, bound to a claim, or released by a claim. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#phase≤
string
ì
reasonà"{reason is a brief CamelCase string that describes any failure and is meant for machine parsing and tidy display in the CLI.≤
string
∞
3io.k8s.api.core.v1.PhotonPersistentDiskVolumeSource¯"8Represents a Photon Controller persistent disk resource.öpdID≤
object ®
Œ
fsType√"µfsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified.≤
string
U
pdIDM"@pdID is the ID that identifies Photon Controller persistent disk≤
string
∂
io.k8s.api.core.v1.Podõ"wPod is a collection of containers that can run on a host. This resource is created by clients and scheduled onto hosts.≤
object ≈

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
÷
specÕ
(#/definitions/io.k8s.api.core.v1.PodSpec"†Specification of the desired behavior of the pod. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
ó
statuså
*#/definitions/io.k8s.api.core.v1.PodStatus"›Most recently observed status of the pod. This data may not be up to date. Populated by the system. Read-only. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙K
x-kubernetes-group-version-kind(&- group: ""
  kind: Pod
  version: v1

ä
io.k8s.api.core.v1.PodAffinityÁ"?Pod affinity is a group of inter pod affinity scheduling rules.≤
object ó
í
/preferredDuringSchedulingIgnoredDuringExecutionﬁ"ÏThe scheduler will prefer to schedule pods to nodes that satisfy the affinity expressions specified by this field, but it may choose a node that violates one or more of the expressions. The node that is most preferred is the one with the greatest sum of weights, i.e. for each node that meets all of the scheduling requirements (resource request, requiredDuringScheduling affinity expressions, etc.), compute a sum by iterating through the elements of this field and adding "weight" to the sum if the node has pods which matches the corresponding podAffinityTerm; the node(s) with the highest sum are the most preferred.≤
array∫<
:
8#/definitions/io.k8s.api.core.v1.WeightedPodAffinityTerm˙#
x-kubernetes-list-type	atomic

ˇ
.requiredDuringSchedulingIgnoredDuringExecutionÃ"‚If the affinity requirements specified by this field are not met at scheduling time, the pod will not be scheduled onto the node. If the affinity requirements specified by this field cease to be met at some point during pod execution (e.g. due to a pod label update), the system may or may not try to eventually evict the pod from its node. When there are multiple elements, the lists of nodes corresponding to each podAffinityTerm are intersected, i.e. all terms must be satisfied.≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.PodAffinityTerm˙#
x-kubernetes-list-type	atomic

ÿ
"io.k8s.api.core.v1.PodAffinityTerm±"ﬂDefines a set of pods (namely those matching the labelSelector relative to the given namespace(s)) that this pod should be co-located (affinity) or not co-located (anti-affinity) with, where co-located is defined as running on a node whose value of the label with key <topologyKey> matches that of any node on which a pod of the set of pods is runningötopologyKey≤
object ≤
»
labelSelector∂
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"rA label query over a set of resources, in this case pods. If it's null, this PodAffinityTerm matches with no Pods.
´
matchLabelKeysò"’MatchLabelKeys is a set of pod label keys to select which pods will be taken into consideration. The keys are used to lookup values from the incoming pod labels, those key-value labels are merged with `labelSelector` as `key in (value)` to select the group of existing pods which pods will be taken into consideration for the incoming pod's pod (anti) affinity. Keys that don't exist in the incoming pod labels will be ignored. The default value is empty. The same key is forbidden to exist in both matchLabelKeys and labelSelector. Also, matchLabelKeys cannot be set when labelSelector isn't set.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

∫
mismatchLabelKeys§"·MismatchLabelKeys is a set of pod label keys to select which pods will be taken into consideration. The keys are used to lookup values from the incoming pod labels, those key-value labels are merged with `labelSelector` as `key notin (value)` to select the group of existing pods which pods will be taken into consideration for the incoming pod's pod (anti) affinity. Keys that don't exist in the incoming pod labels will be ignored. The default value is empty. The same key is forbidden to exist in both mismatchLabelKeys and labelSelector. Also, mismatchLabelKeys cannot be set when labelSelector isn't set.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ë
namespaceSelector˚
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"∂A label query over the set of namespaces that the term applies to. The term is applied to the union of the namespaces selected by this field and the ones listed in the namespaces field. null selector and null or empty namespaces list means "this pod's namespace". An empty selector ({}) matches all namespaces.
Ï

namespaces›"önamespaces specifies a static list of namespace names that the term applies to. The term is applied to the union of the namespaces listed in this field and the ones selected by namespaceSelector. null or empty namespaces list and null namespaceSelector means "this pod's namespace".≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ˆ
topologyKeyÊ"ÿThis pod should be co-located (affinity) or not co-located (anti-affinity) with the pods matching the labelSelector in the specified namespaces, where co-located is defined as running on a node whose value of the label with key topologyKey matches that of any node on which any of the selected pods is running. Empty topologyKey is not allowed.≤
string
≥
"io.k8s.api.core.v1.PodAntiAffinityå"IPod anti affinity is a group of inter pod anti affinity scheduling rules.≤
object ≤
£
/preferredDuringSchedulingIgnoredDuringExecutionÔ"˝The scheduler will prefer to schedule pods to nodes that satisfy the anti-affinity expressions specified by this field, but it may choose a node that violates one or more of the expressions. The node that is most preferred is the one with the greatest sum of weights, i.e. for each node that meets all of the scheduling requirements (resource request, requiredDuringScheduling anti-affinity expressions, etc.), compute a sum by iterating through the elements of this field and subtracting "weight" from the sum if the node has pods which matches the corresponding podAffinityTerm; the node(s) with the highest sum are the most preferred.≤
array∫<
:
8#/definitions/io.k8s.api.core.v1.WeightedPodAffinityTerm˙#
x-kubernetes-list-type	atomic

â
.requiredDuringSchedulingIgnoredDuringExecution÷"ÏIf the anti-affinity requirements specified by this field are not met at scheduling time, the pod will not be scheduled onto the node. If the anti-affinity requirements specified by this field cease to be met at some point during pod execution (e.g. due to a pod label update), the system may or may not try to eventually evict the pod from its node. When there are multiple elements, the lists of nodes corresponding to each podAffinityTerm are intersected, i.e. all terms must be satisfied.≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.PodAffinityTerm˙#
x-kubernetes-list-type	atomic

Ó
+io.k8s.api.core.v1.PodCertificateProjectionæ"\PodCertificateProjection provides a private key and X.509 certificate in the pod filesystem.ö
signerNameökeyType≤
object ∫
”
certificateChainPath∫"¨Write the certificate chain at this path in the projected volume.

Most applications should use credentialBundlePath.  When using keyPath and certificateChainPath, your application needs to check that the key and leaf certificate are consistent, because it is possible to read the files mid-rotation.≤
string
°
credentialBundlePathà"˙Write the credential bundle at this path in the projected volume.

The credential bundle is a single file that contains multiple PEM blocks. The first PEM block is a PRIVATE KEY block, containing a PKCS#8 private key.

The remaining blocks are CERTIFICATE blocks, containing the issued certificate chain from the signer (leaf and any intermediates).

Using credentialBundlePath lets your Pod's application code make a single atomic read that retrieves a consistent key and certificate chain.  If you project them to separate files, your application code will need to additionally check that the leaf certificate was issued to the key.≤
string
∏
keyPath¨"ûWrite the key at this path in the projected volume.

Most applications should use credentialBundlePath.  When using keyPath and certificateChainPath, your application needs to check that the key and leaf certificate are consistent, because it is possible to read the files mid-rotation.≤
string
Æ
keyType¢"îThe type of keypair Kubelet will generate for the pod.

Valid values are "RSA3072", "RSA4096", "ECDSAP256", "ECDSAP384", "ECDSAP521", and "ED25519".≤
string
∫
maxExpirationSeconds°int32"ãmaxExpirationSeconds is the maximum lifetime permitted for the certificate.

Kubelet copies this value verbatim into the PodCertificateRequests it generates for this projection.

If omitted, kube-apiserver will set it to 86400(24 hours). kube-apiserver will reject values shorter than 3600 (1 hour).  The maximum allowable value is 7862400 (91 days).

The signer implementation is then free to issue a certificate with any lifetime *shorter* than MaxExpirationSeconds, but no shorter than 3600 seconds (1 hour).  This constraint is enforced by kube-apiserver. `kubernetes.io` signers will never issue certificates with a lifetime longer than 24 hours.≤	
integer
U

signerNameG":Kubelet's generated CSRs will be addressed to this signer.≤
string
ˆ
userÌint64"◊user is Optional: The owner UID of the created file. If specified, the item-level user field takes precedence over defaultUser. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
ƒ
userAnnotations∞"íuserAnnotations allow pod authors to pass additional information to the signer implementation.  Kubernetes does not restrict or validate this metadata in any way.

These values are copied verbatim into the `spec.unverifiedUserAnnotations` field of the PodCertificateRequest objects that Kubelet creates.

Entries are subject to the same validation as object metadata annotations, with the addition that all keys must be domain-prefixed. No restrictions are placed on values, except an overall size limitation on the entire field.

Signers should document the keys and values they support. Signers should deny requests that contain keys they do not recognize.™
≤
string≤
object
†
io.k8s.api.core.v1.PodCondition¸"DPodCondition contains details for the current condition of this pod.ötypeöstatus≤
object ó
n
lastProbeTime]
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time""Last time we probed the condition.
ë
lastTransitionTime{
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"@Last time the condition transitioned from one status to another.
X
messageM"@Human-readable message indicating details about last transition.≤
string
Ü
observedGenerationpint64"[If set, this represents the .metadata.generation that the pod condition was set based upon.≤	
integer
^
reasonT"GUnique, one-word, CamelCase reason for the condition's last transition.≤
string
∑
status¨"ûStatus is the status of the condition. Can be True, False, Unknown. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#pod-conditions≤
string
ì
typeä"}Type is the type of the condition. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#pod-conditions≤
string
÷
io.k8s.api.core.v1.PodDNSConfig≤"_PodDNSConfig defines the DNS parameters of a pod in addition to those generated from DNSPolicy.≤
object ¬
Í
nameservers⁄"óA list of DNS name server IP addresses. This will be appended to the base nameservers generated from DNSPolicy. Duplicated nameservers will be removed.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

€
optionsœ"‚A list of DNS resolver options. This will be merged with the base options generated from DNSPolicy. Duplicated entries will be removed. Resolution options given in Options will override those that appear in the base DNSPolicy.≤
array∫7
5
3#/definitions/io.k8s.api.core.v1.PodDNSConfigOption˙#
x-kubernetes-list-type	atomic

Ù
searchesÁ"§A list of DNS search domains for host-name lookup. This will be appended to the base search paths generated from DNSPolicy. Duplicated search paths will be removed.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ˇ
%io.k8s.api.core.v1.PodDNSConfigOption’"9PodDNSConfigOption defines DNS resolver options of a pod.≤
object ã
G
name?"2Name is this DNS resolver option's name. Required.≤
string
@
value7"*Value is this DNS resolver option's value.≤
string
Í
1io.k8s.api.core.v1.PodExtendedResourceClaimStatus¥"ŒPodExtendedResourceClaimStatus is stored in the PodStatus for the extended resource requests backed by DRA. It stores the generated name for the corresponding special ResourceClaim created by the scheduler.örequestMappingsöresourceClaimName≤
object Æ
ò
requestMappingsÑ"âRequestMappings identifies the mapping of <container, extended resource backed by DRA> to  device request in the generated ResourceClaim.≤
array∫E
C
A#/definitions/io.k8s.api.core.v1.ContainerExtendedResourceRequest˙#
x-kubernetes-list-type	atomic

ê
resourceClaimName{"nResourceClaimName is the name of the ResourceClaim that was generated for the Pod in the namespace of the Pod.≤
string
©
io.k8s.api.core.v1.PodIPå":PodIP represents a single IP address allocated to the pod.öip≤
object =
;
ip5"(IP is the IP address assigned to the pod≤
string
£	
io.k8s.api.core.v1.PodListÑ	"PodList is a list of Pods.öitems≤
object ˇ
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
≠
items£"lList of pods. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md≤
array∫(
&
$#/definitions/io.k8s.api.core.v1.Pod
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙O
x-kubernetes-group-version-kind,*- group: ""
  kind: PodList
  version: v1

„
io.k8s.api.core.v1.PodOS∆")PodOS defines the OS parameters of a pod.öname≤
object Ö
Ç
name˘"ÎName is the name of the operating system. The currently supported values are linux and windows. Additional value may be defined in future and can be one of: https://github.com/opencontainers/runtime-spec/blob/master/config.md#platform-specific-configuration Clients should expect to handle additional values and treat unrecognized values in this field as os: null≤
string
ı
#io.k8s.api.core.v1.PodReadinessGateÕ":PodReadinessGate contains the reference to a pod conditionöconditionType≤
object s
q
conditionType`"SConditionType refers to a condition in the pod's condition list with matching type.≤
string
¯
#io.k8s.api.core.v1.PodResourceClaim–"ÌPodResourceClaim references exactly one ResourceClaim, either directly or by naming a ResourceClaimTemplate which is then turned into a ResourceClaim for the pod.

It adds a name to it that uniquely identifies the ResourceClaim inside the Pod. Containers that need access to the ResourceClaim reference it with this name.

When the DRAWorkloadResourceClaims feature gate is enabled and this Pod belongs to a PodGroup, a PodResourceClaim is matched to a PodGroupResourceClaim if all of their fields are equal (Name, ResourceClaimName, and ResourceClaimTemplateName). A matched claim references a single ResourceClaim shared across all Pods in the PodGroup, reserved for the PodGroup in ResourceClaimStatus.ReservedFor rather than for individual Pods.öname≤
object  
k
namec"VName uniquely identifies this resource claim inside the pod. This must be a DNS_LABEL.≤
string
À
resourceClaimNameµ"ßResourceClaimName is the name of a ResourceClaim object in the same namespace as this pod.

Exactly one of ResourceClaimName and ResourceClaimTemplateName must be set.≤
string
å

resourceClaimTemplateNameÓ	"‡	ResourceClaimTemplateName is the name of a ResourceClaimTemplate object in the same namespace as this pod.

The template will be used to create a new ResourceClaim, which will be bound to this pod. When this pod is deleted, the ResourceClaim will also be deleted. The pod name and resource name, along with a generated component, will be used to form a unique name for the ResourceClaim, which will be recorded in pod.status.resourceClaimStatuses.

When the DRAWorkloadResourceClaims feature gate is enabled and the pod belongs to a PodGroup that defines a PodGroupResourceClaim with the same Name and ResourceClaimTemplateName, this PodResourceClaim resolves to the ResourceClaim generated for the PodGroup. All pods in the group that define an equivalent PodResourceClaim matching the PodGroupResourceClaim's Name and ResourceClaimTemplateName share the same generated ResourceClaim. ResourceClaims generated for a PodGroup are owned by the PodGroup and their lifecycles are tied to the PodGroup instead of any individual pod.

This field is immutable and no changes will be made to the corresponding ResourceClaim by the control plane after creating the ResourceClaim.

Exactly one of ResourceClaimName and ResourceClaimTemplateName must be set.≤
string
–
)io.k8s.api.core.v1.PodResourceClaimStatus¢"∑PodResourceClaimStatus is stored in the PodStatus for each PodResourceClaim which references a ResourceClaimTemplate. It stores the generated name for the corresponding ResourceClaim.öname≤
object “
«
nameæ"∞Name uniquely identifies this resource claim inside the pod. This must match the name of an entry in pod.spec.resourceClaims, which implies that the string must be a DNS_LABEL.≤
string
Ö
resourceClaimNameÔ"·ResourceClaimName is the name of the ResourceClaim that was generated for the Pod in the namespace of the Pod.

When the DRAWorkloadResourceClaims feature is enabled and the corresponding PodResourceClaim matches a PodGroupResourceClaim made by the Pod's PodGroup, then this is the name of the ResourceClaim generated and reserved for the PodGroup.

If this is unset, then generating a ResourceClaim was not necessary. The pod.spec.resourceClaims entry can be ignored in this case.≤
string
Ë
$io.k8s.api.core.v1.PodSchedulingGateø"APodSchedulingGate is associated to a Pod to guard its scheduling.öname≤
object g
e
name]"PName of the scheduling gate. Each scheduling gate must have a unique name field.≤
string
î
%io.k8s.api.core.v1.PodSchedulingGroupÍ"—PodSchedulingGroup identifies the runtime scheduling group instance that a Pod belongs to. The scheduler uses this information to apply workload-aware scheduling semantics. Exactly one field must be specified.≤
object ∞
≠
podGroupNameú"éPodGroupName specifies the name of the standalone PodGroup object that represents the runtime instance of this group. Must be a DNS subdomain.≤
string˙T
x-kubernetes-unions=;- fields-to-discriminateBy:
    podGroupName: PodGroupName

¢3
%io.k8s.api.core.v1.PodSecurityContext¯2"ÙPodSecurityContext holds pod-level security attributes and common container settings. Some fields are also present in container.securityContext.  Field values of container.securityContext take precedence over field values of PodSecurityContext.≤
object Ú0
◊
appArmorProfile√
0#/definitions/io.k8s.api.core.v1.AppArmorProfile"éappArmorProfile is the AppArmor options to use by the containers in this pod. Note that this field cannot be set when spec.os.name is windows.
â
fsGroup˝int64"ÁA special supplemental group that applies to all containers in a pod. Some volume types allow the Kubelet to change the ownership of that volume to be owned by the pod:

1. The owning GID will be the FSGroup 2. The setgid bit is set (new files created in the volume will be owned by FSGroup) 3. The permission bits are OR'd with rw-rw----

If unset, the Kubelet will not modify the ownership and permissions of any volume. Note that this field cannot be set when spec.os.name is windows.≤	
integer
Ò
fsGroupChangePolicyŸ"ÀfsGroupChangePolicy defines behavior of changing ownership and permission of the volume before being exposed inside Pod. This field will only apply to volume types which support fsGroup based ownership(and permissions). It will have no effect on ephemeral volume types such as: secret, configmaps and emptydir. Valid values are "OnRootMismatch" and "Always". If not specified, "Always" is used. Note that this field cannot be set when spec.os.name is windows.≤
string
‰

runAsGroup’int64"øThe GID to run the entrypoint of the container process. Uses runtime default if unset. May also be set in SecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence for that container. Note that this field cannot be set when spec.os.name is windows.≤	
integer
∫
runAsNonRoot©"öIndicates that the container must run as a non-root user. If true, the Kubelet will validate the image at runtime to ensure that it does not run as UID 0 (root) and fail to start the container if it does. If unset or false, no such validation will be performed. May also be set in SecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence.≤	
boolean
Å
	runAsUserÛint64"›The UID to run the entrypoint of the container process. Defaults to user specified in image metadata if unspecified. May also be set in SecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence for that container. Note that this field cannot be set when spec.os.name is windows.≤	
integer
Õ

seLinuxChangePolicyµ
"ß
seLinuxChangePolicy defines how the container's SELinux label is applied to all volumes used by the Pod. It has no effect on nodes that do not support SELinux or to volumes does not support SELinux. Valid values are "MountOption" and "Recursive".

"Recursive" means relabeling of all files on all Pod volumes by the container runtime. This may be slow for large volumes, but allows mixing privileged and unprivileged Pods sharing the same volume on the same node.

"MountOption" mounts all eligible Pod volumes with `-o context` mount option. This requires all Pods that share the same volume to use the same SELinux label. It is not possible to share the same volume among privileged and unprivileged Pods. Eligible volumes are in-tree FibreChannel and iSCSI volumes, and all CSI volumes whose CSI driver announces SELinux support by setting spec.seLinuxMount: true in their CSIDriver instance. Other volumes are always re-labelled recursively.

If not specified, "MountOption" is used.

This field affects only Pods that have SELinux label set, either in PodSecurityContext or in SecurityContext of all containers.

All Pods that use the same volume should use the same seLinuxChangePolicy, otherwise some pods can get stuck in ContainerCreating state. Note that this field cannot be set when spec.os.name is windows.≤
string
∆
seLinuxOptions≥
/#/definitions/io.k8s.api.core.v1.SELinuxOptions"ˇThe SELinux context to be applied to all containers. If unspecified, the container runtime will allocate a random SELinux context for each container.  May also be set in SecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence for that container. Note that this field cannot be set when spec.os.name is windows.
¿
seccompProfile≠
/#/definitions/io.k8s.api.core.v1.SeccompProfile"zThe seccomp options to use by the containers in this pod. Note that this field cannot be set when spec.os.name is windows.
¢
supplementalGroupsã"¿A list of groups applied to the first process run in each container, in addition to the container's primary GID and fsGroup (if specified).  If the SupplementalGroupsPolicy feature is enabled, the supplementalGroupsPolicy field determines whether these are in addition to or instead of any group memberships defined in the container image. If unspecified, no additional groups are added, though group memberships defined in the container image may still be used, depending on the supplementalGroupsPolicy field. Note that this field cannot be set when spec.os.name is windows.≤
array∫
int64≤	
integer˙#
x-kubernetes-list-type	atomic

¢
supplementalGroupsPolicyÖ"˜Defines how supplemental groups of the first container processes are calculated. Valid values are "Merge" and "Strict". If not specified, "Merge" is used. (Alpha) Using the field requires the SupplementalGroupsPolicy feature gate to be enabled and the container runtime must implement support for this feature. Note that this field cannot be set when spec.os.name is windows.≤
string
∏
sysctls¨"ÀSysctls hold a list of namespaced sysctls used for the pod. Pods with unsupported sysctls (by the container runtime) might fail to launch. Note that this field cannot be set when spec.os.name is windows.≤
array∫+
)
'#/definitions/io.k8s.api.core.v1.Sysctl˙#
x-kubernetes-list-type	atomic

å
windowsOptions˘
>#/definitions/io.k8s.api.core.v1.WindowsSecurityContextOptions"∂The Windows specific settings applied to all containers. If unspecified, the options within a container's SecurityContext will be used. If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence. Note that this field cannot be set when spec.os.name is linux.
Êí
io.k8s.api.core.v1.PodSpec∆í""PodSpec is a description of a pod.ö
containers≤
object Öí
¸
activeDeadlineSeconds‚int64"ÃOptional duration in seconds the pod may be active on the node relative to StartTime before the system will actively try to mark it failed and kill associated containers. Value must be a positive integer.≤	
integer
g
affinity[
)#/definitions/io.k8s.api.core.v1.Affinity".If specified, the pod's scheduling constraints
ï
automountServiceAccountTokenu"gAutomountServiceAccountToken indicates whether a service account token should be automatically mounted.≤	
boolean
â

containers˙"õList of containers belonging to the pod. Containers cannot currently be added or removed. There must be at least one container in a Pod. Cannot be updated.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.Container˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

∆
	dnsConfig∏
-#/definitions/io.k8s.api.core.v1.PodDNSConfig"ÜSpecifies the DNS parameters of a pod. Parameters specified here will be merged to the generated DNS configuration based on DNSPolicy.
ˆ
	dnsPolicyË"⁄Set DNS policy for the pod. Defaults to "ClusterFirst". Valid values are 'ClusterFirstWithHostNet', 'ClusterFirst', 'Default' or 'None'. DNS parameters given in DNSConfig will be merged with the policy selected with DNSPolicy. To have DNS options set along with hostNetwork, you have to specify DNS policy explicitly to 'ClusterFirstWithHostNet'.≤
string
€
enableServiceLinksƒ"µEnableServiceLinks indicates whether information about services should be injected into pod's environment variables, matching the syntax of Docker links. Optional: Defaults to true.≤	
boolean
Ê
ephemeralContainersŒ"ÊList of ephemeral containers run in this pod. Ephemeral containers may be run in an existing pod to perform user-initiated actions such as debugging. This list cannot be specified when creating a pod, and it cannot be modified by updating the pod spec. In order to add an ephemeral container to an existing pod, use the pod's ephemeralcontainers subresource.≤
array∫7
5
3#/definitions/io.k8s.api.core.v1.EphemeralContainer˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

ë

evictionResponders˙	"ìevictionResponders reference responders that react to Evictions based on EvictionRequests. Responders should observe and communicate through the Eviction Resource API to help with the graceful termination of a pod. The responders are selected sequentially, according to their specified priority.

Responders should periodically report on an eviction progress by updating the .status.responders[].heartbeatTime field of the Eviction object. If this field is not updated within the heartbeat deadline defined by the Eviction API (currently 20 minutes), the eviction is passed over to the next responder with a lower priority. If there is no other responder, the last default imperative-eviction.k8s.io/evictor responder with a priority of 100 will evict the pod using the imperative Eviction API (pods/<name>/eviction subresource).

The maximum length of the responders list is 10. Responders are not supported when the pod is part of a PodGroup (.spec.schedulingGroup is set). This field can only be set on creation and is immutable afterwards.≤
array∫6
4
2#/definitions/io.k8s.api.core.v1.EvictionResponder˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

ÿ
hostAliases»"nHostAliases is an optional list of hosts and IPs that will be injected into the pod's hosts file if specified.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.HostAlias˙%
x-kubernetes-list-map-keys- ip
˙ 
x-kubernetes-list-typemap
˙%
x-kubernetes-patch-merge-keyip
˙'
x-kubernetes-patch-strategymerge

R
hostIPCG"9Use the host's ipc namespace. Optional: Default to false.≤	
boolean
ã
hostNetwork˚"ÏHost networking requested for this pod. Use the host's network namespace. When using HostNetwork you should specify ports so the scheduler is aware. When `hostNetwork` is true, specified `hostPort` fields in port definitions must match `containerPort`, and unspecified `hostPort` fields in port definitions are defaulted to match `containerPort`. Default to false.≤	
boolean
R
hostPIDG"9Use the host's pid namespace. Optional: Default to false.≤	
boolean
ò
	hostUsersä"˚Use the host's user namespace. Optional: Default to true. If set to true or not present, the pod will be run in the host user namespace, useful for when the pod needs a feature only available to the host user namespace, such as loading a kernel module with CAP_SYS_MODULE. When set to false, a new userns is created for the pod. Setting false is useful for mitigating container breakout vulnerabilities even allowing users to run their containers as root without actually having root privileges on the host.≤	
boolean
Ü
hostnamez"mSpecifies the hostname of the Pod If not specified, the pod's hostname will be set to a system-defined value.≤
string
∏
hostnameOverride£"ïHostnameOverride specifies an explicit override for the pod's hostname as perceived by the pod. This field only specifies the pod's hostname and does not affect its DNS records. When this field is set to a non-empty string: - It takes precedence over the values set in `hostname` and `subdomain`. - The Pod's hostname will be set to this value. - `setHostnameAsFQDN` must be nil or set to false. - `hostNetwork` must be set to false.

This field must be a valid DNS subdomain as defined in RFC 1123 and contain at most 64 characters.≤
string
‘
imagePullSecretsø"’ImagePullSecrets is an optional list of references to secrets in the same namespace to use for pulling any of the images used by this PodSpec. If specified, these secrets will be passed to individual puller implementations for them to use. More info: https://kubernetes.io/docs/concepts/containers/images#specifying-imagepullsecrets-on-a-pod≤
array∫9
7
5#/definitions/io.k8s.api.core.v1.LocalObjectReference˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

”
initContainers¿"·List of initialization containers belonging to the pod. Init containers are executed in order prior to containers being started. If any init container fails, the pod is considered to have failed and is handled according to its restartPolicy. The name for an init container or normal container must be unique among all containers. Init containers may not have Lifecycle actions, Readiness probes, Liveness probes, or Startup probes. The resourceRequirements of an init container are taken into account during scheduling by finding the highest request/limit for each resource type, and then using the max of that value or the sum of the normal containers. Limits are applied to init containers in a similar fashion. Init containers cannot currently be added or removed. Cannot be updated. More info: https://kubernetes.io/docs/concepts/workloads/pods/init-containers/≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.Container˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

«
nodeName∫"¨NodeName indicates in which node this pod is scheduled. If empty, this pod is a candidate for scheduling by the scheduler defined in schedulerName. Once this field is set, the kubelet for this node becomes responsible for the lifecycle of this pod. This field should not be used to express a desire for the pod to be scheduled on a specific node. https://kubernetes.io/docs/concepts/scheduling-eviction/assign-pod-node/#nodename≤
string
¡
nodeSelector∞"ÌNodeSelector is a selector which must be true for the pod to fit on a node. Selector which must match a node's labels for the pod to be scheduled on that node. More info: https://kubernetes.io/docs/concepts/configuration/assign-pod-node/™
≤
string≤
object˙"
x-kubernetes-map-type	atomic

§

osù

&#/definitions/io.k8s.api.core.v1.PodOS"Ú	Specifies the OS of the containers in the pod. Some pod and container fields are restricted if this is set.

If the OS field is set to linux, the following fields must be unset: -securityContext.windowsOptions

If the OS field is set to windows, following fields must be unset: - spec.hostPID - spec.hostIPC - spec.hostUsers - spec.resources - spec.securityContext.appArmorProfile - spec.securityContext.seLinuxOptions - spec.securityContext.seccompProfile - spec.securityContext.fsGroup - spec.securityContext.fsGroupChangePolicy - spec.securityContext.sysctls - spec.shareProcessNamespace - spec.securityContext.runAsUser - spec.securityContext.runAsGroup - spec.securityContext.supplementalGroups - spec.securityContext.supplementalGroupsPolicy - spec.containers[*].securityContext.appArmorProfile - spec.containers[*].securityContext.seLinuxOptions - spec.containers[*].securityContext.seccompProfile - spec.containers[*].securityContext.capabilities - spec.containers[*].securityContext.readOnlyRootFilesystem - spec.containers[*].securityContext.privileged - spec.containers[*].securityContext.allowPrivilegeEscalation - spec.containers[*].securityContext.procMount - spec.containers[*].securityContext.runAsUser - spec.containers[*].securityContext.runAsGroup
¸
overheadÔ"üOverhead represents the resource overhead associated with running a pod for a given RuntimeClass. This field will be autopopulated at admission time by the RuntimeClass admission controller. If the RuntimeClass admission controller is enabled, overhead must not be set in Pod create requests. The RuntimeClass admission controller will reject Pod create requests which have the overhead already set. If RuntimeClass is configured and selected in the PodSpec, Overhead will be set to the value defined in the corresponding RuntimeClass, otherwise it will remain unset and treated as zero. More info: https://git.k8s.io/enhancements/keps/sig-node/688-pod-overhead/README.md™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
Ÿ
preemptionPolicyƒ"∂PreemptionPolicy is the Policy for preempting pods with lower priority. One of Never, PreemptLowerPriority. When Priority Admission Controller is enabled, it prevents users from setting this field. The admission controller populates this field from PriorityClassName. Defaults to PreemptLowerPriority if unset.≤
string
œ
priority¬int32"¨The priority value. Various system components use this field to find the priority of the pod. When Priority Admission Controller is enabled, it prevents users from setting this field. The admission controller populates this field from PriorityClassName. The higher the value, the higher the priority.≤	
integer
î
priorityClassName˛"If specified, indicates the pod's priority. "system-node-critical" and "system-cluster-critical" are two special keywords which indicate the highest priorities with the former being the highest priority. Any other name must be defined by creating a PriorityClass object with that name. If not specified, the pod priority will be default or zero if there is no default.≤
string
ô
readinessGatesÜ"õIf specified, all readiness gates will be evaluated for pod readiness. A pod is ready when all its containers are ready AND all conditions specified in the readiness gates have status equal to "True" More info: https://git.k8s.io/enhancements/keps/sig-network/580-pod-readiness-gates≤
array∫5
3
1#/definitions/io.k8s.api.core.v1.PodReadinessGate˙#
x-kubernetes-list-type	atomic

¬
resourceClaimsØ"æResourceClaims defines which ResourceClaims must be allocated and reserved before the Pod is allowed to start. The resources will be made available to those containers which consume them by name.

This is a stable field but requires that the DynamicResourceAllocation feature gate is enabled.

This field is immutable.≤
array∫5
3
1#/definitions/io.k8s.api.core.v1.PodResourceClaim˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙2
x-kubernetes-patch-strategymerge,retainKeys

å
	resources˛
5#/definitions/io.k8s.api.core.v1.ResourceRequirements"ƒResources is the total amount of CPU and Memory resources required by all containers in the pod. It supports specifying Requests and Limits for "cpu", "memory" and "hugepages-" resource names only. ResourceClaims are not supported.

This field enables fine-grained control over resource allocation for the entire pod, allowing resource sharing among containers in a pod.

This is an alpha field and requires enabling the PodLevelResources feature gate.
£
restartPolicyë"ÉRestart policy for all containers within the pod. One of Always, OnFailure, Never. In some contexts, only a subset of those values may be permitted. Default to Always. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle/#restart-policy≤
string
√
runtimeClassNameÆ"†RuntimeClassName refers to a RuntimeClass object in the node.k8s.io group, which should be used to run this pod.  If no RuntimeClass resource matches the named class, the pod will not be run. If unset or empty, the "legacy" RuntimeClass will be used, which is an implicit class with an empty definition that uses the default runtime handler. More info: https://git.k8s.io/enhancements/keps/sig-node/585-runtime-class≤
string
£
schedulerNameë"ÉIf specified, the pod will be dispatched by specified scheduler. If not specified, the pod will be dispatched by default scheduler.≤
string
∂
schedulingGates¢"ªSchedulingGates is an opaque list of values that if specified will block scheduling the pod. If schedulingGates is not empty, the pod will stay in the SchedulingGated state and the scheduler will not attempt to schedule the pod.

SchedulingGates can only be set at pod creation time, and be removed only afterwards.≤
array∫6
4
2#/definitions/io.k8s.api.core.v1.PodSchedulingGate˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge

»
schedulingGroup¥
3#/definitions/io.k8s.api.core.v1.PodSchedulingGroup"¸SchedulingGroup provides a reference to the immediate scheduling runtime grouping object that this Pod belongs to. This field is used by the scheduler to identify the group and apply the correct group scheduling policies. The association with a group also impacts other lifecycle aspects of a Pod that are relevant in a wider context of scheduling like preemption, resource attachment, etc. If not specified, the Pod is treated as a single unit in all of these aspects. The group object referenced by this field may not exist at the time the Pod is created. This field is immutable, but a group object with the same name may be recreated with different policies. Doing this during pod scheduling may result in the placement not conforming to the expected policies.
Û
securityContextﬂ
3#/definitions/io.k8s.api.core.v1.PodSecurityContext"ßSecurityContext holds pod-level security attributes and common container settings. Optional: Defaults to empty.  See type description for default values of each field.
ë
serviceAccount"rDeprecatedServiceAccount is a deprecated alias for ServiceAccountName. Deprecated: Use serviceAccountName instead.≤
string
–
serviceAccountNameπ"´ServiceAccountName is the name of the ServiceAccount to use to run this pod. More info: https://kubernetes.io/docs/tasks/configure-pod-container/configure-service-account/≤
string
Ä
setHostnameAsFQDNÍ"€If true the pod's hostname will be configured as the pod's FQDN, rather than the leaf name (the default). In Linux containers, this means setting the FQDN in the hostname field of the kernel (the nodename field of struct utsname). In Windows containers, this means setting the registry value of hostname for the registry key HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters to FQDN. If a pod does not have FQDN, this has no effect. Default to false.≤	
boolean
Ù
shareProcessNamespace⁄"ÀShare a single process namespace between all of the containers in a pod. When this is set containers will be able to view and signal processes from other containers in the same pod, and the first process in each container will not be assigned PID 1. HostPID and ShareProcessNamespace cannot both be set. Optional: Default to false.≤	
boolean
Œ
	subdomain¿"≤If specified, the fully qualified Pod hostname will be "<hostname>.<subdomain>.<pod namespace>.svc.<cluster domain>". If not specified, the pod will not have a domainname at all.≤
string
˝
terminationGracePeriodSeconds€int64"≈Optional duration in seconds the pod needs to terminate gracefully. May be decreased in delete request. Value must be non-negative integer. The value zero indicates stop immediately via the kill signal (no opportunity to shut down). If this value is nil, the default grace period will be used instead. The grace period is the duration in seconds after the processes running in the pod are sent a termination signal and the time when the processes are forcibly halted with a kill signal. Set this value longer than the expected cleanup time for your process. Defaults to 30 seconds.≤	
integer
ò
tolerationsà"$If specified, the pod's tolerations.≤
array∫/
-
+#/definitions/io.k8s.api.core.v1.Toleration˙#
x-kubernetes-list-type	atomic

˛
topologySpreadConstraints‡"–TopologySpreadConstraints describes how a group of pods ought to spread across topology domains. Scheduler will schedule pods in a way which abides by the constraints. All topologySpreadConstraints are ANDed.≤
array∫=
;
9#/definitions/io.k8s.api.core.v1.TopologySpreadConstraint˙B
x-kubernetes-list-map-keys$"- topologyKey
- whenUnsatisfiable
˙ 
x-kubernetes-list-typemap
˙.
x-kubernetes-patch-merge-keytopologyKey
˙'
x-kubernetes-patch-strategymerge

˘
volumesÌ"ÜList of volumes that can be mounted by containers belonging to the pod. More info: https://kubernetes.io/docs/concepts/storage/volumes≤
array∫+
)
'#/definitions/io.k8s.api.core.v1.Volume˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙2
x-kubernetes-patch-strategymerge,retainKeys

ØI
io.k8s.api.core.v1.PodStatuséI"∂PodStatus represents information about the status of a pod. Status may trail the actual state of a system, especially if the node that hosts the pod cannot contact the control plane.≤
object ∆G
ü
allocatedResourcesà"∏AllocatedResources is the total requests allocated for this pod by the node. If pod-level requests are not set, this will be the total requests aggregated across containers in the pod.™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
Ë

conditionsŸ"xCurrent service state of pod. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#pod-conditions≤
array∫1
/
-#/definitions/io.k8s.api.core.v1.PodCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

Á
containerStatuses—"ÁStatuses of containers in this pod. Each container in the pod should have at most one status in this list, and all statuses should be for containers in the pod. However this is not enforced. If a status for a non-existent container is present in the list, or the list has duplicate names, the behavior of various Kubernetes components is not defined and those statuses might be ignored. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#pod-and-container-status≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.ContainerStatus˙#
x-kubernetes-list-type	atomic

ó
ephemeralContainerStatuses¯"éStatuses for any ephemeral containers that have run in this pod. Each ephemeral container in the pod should have at most one status in this list, and all statuses should be for containers in the pod. However this is not enforced. If a status for a non-existent container is present in the list, or the list has duplicate names, the behavior of various Kubernetes components is not defined and those statuses might be ignored. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#pod-and-container-status≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.ContainerStatus˙#
x-kubernetes-list-type	atomic

í
extendedResourceClaimStatuss
?#/definitions/io.k8s.api.core.v1.PodExtendedResourceClaimStatus"0Status of extended resource claim backed by DRA.
°
hostIPñ"àhostIP holds the IP address of the host to which the pod is assigned. Empty if the pod has not started yet. A pod can be assigned to a node that has a problem in kubelet which in turns mean that HostIP will not be updated even if there is a node is assigned to pod≤
string
ï
hostIPsâ"÷hostIPs holds the IP addresses allocated to the host. If this field is specified, the first entry must match the hostIP field. This list is empty if the pod has not started yet. A pod can be assigned to a node that has a problem in kubelet which in turns means that HostIPs will not be updated even if there is a node is assigned to this pod.≤
array∫+
)
'#/definitions/io.k8s.api.core.v1.HostIP˙#
x-kubernetes-list-type	atomic
˙%
x-kubernetes-patch-merge-keyip
˙'
x-kubernetes-patch-strategymerge

Ö
initContainerStatusesÎ"ÅStatuses of init containers in this pod. The most recent successful non-restartable init container will have ready = true, the most recently started container will have startTime set. Each init container in the pod should have at most one status in this list, and all statuses should be for containers in the pod. However this is not enforced. If a status for a non-existent container is present in the list, or the list has duplicate names, the behavior of various Kubernetes components is not defined and those statuses might be ignored. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle/#pod-and-container-status≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.ContainerStatus˙#
x-kubernetes-list-type	atomic

k
message`"SA human readable message indicating details about why the pod is in this condition.≤
string
‡
$nodeAllocatableResourceClaimStatuses∑"•NodeAllocatableResourceClaimStatuses contains the status of node-allocatable resources that were allocated for this pod through DRA claims. This includes resources currently reported in v1.Node `status.allocatable` that are not extended resources (see https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/#extended-resources). Examples include "cpu", "memory", "ephemeral-storage", and hugepages.≤
array∫G
E
C#/definitions/io.k8s.api.core.v1.NodeAllocatableResourceClaimStatus˙4
x-kubernetes-list-map-keys- resourceClaimName
˙ 
x-kubernetes-list-typemap
˙4
x-kubernetes-patch-merge-keyresourceClaimName
˙'
x-kubernetes-patch-strategymerge

Õ
nominatedNodeName∑"©nominatedNodeName is set only when this pod preempts other pods on the node, but it cannot be scheduled right away as preemption victims receive their graceful termination periods. This field does not guarantee that the pod will be scheduled on this node. Scheduler may decide to place the pod elsewhere if other nodes become available sooner. Scheduler may also decide to give the resources on this node to a higher priority pod that is created after preemption. As a result, this field may be different than PodSpec.nodeName when the pod is scheduled.≤
string
◊
observedGeneration¿int64"™If set, this represents the .metadata.generation that the pod status was set based upon. The PodObservedGenerationTracking feature gate must be enabled to use this field.≤	
integer
∆	
phaseº	"Æ	The phase of a Pod is a simple, high-level summary of where the Pod is in its lifecycle. The conditions array, the reason and message fields, and the individual container status arrays contain more detail about the pod's status. There are five possible phase values:

Pending: The pod has been accepted by the Kubernetes system, but one or more of the container images has not been created. This includes time before being scheduled as well as time spent downloading images over the network, which could take a while. Running: The pod has been bound to a node, and all of the containers have been created. At least one container is still running, or is in the process of starting or restarting. Succeeded: All containers in the pod have terminated in success, and will not be restarted. Failed: All containers in the pod have terminated, and at least one container has terminated in failure. The container either exited with non-zero status or was terminated by the system. Unknown: For some reason the state of the pod could not be obtained, typically due to an error in communicating with the host of the pod.

More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#pod-phase≤
string
{
podIPr"epodIP address allocated to the pod. Routable at least within the cluster. Empty if not yet allocated.≤
string
“
podIPs«"podIPs holds the IP addresses allocated to the pod. If this field is specified, the 0th entry must match the podIP field. Pods may be allocated at most 1 value for each of IPv4 and IPv6. This list is empty if no IPs have been allocated yet.≤
array∫*
(
&#/definitions/io.k8s.api.core.v1.PodIP˙%
x-kubernetes-list-map-keys- ip
˙ 
x-kubernetes-list-typemap
˙%
x-kubernetes-patch-merge-keyip
˙'
x-kubernetes-patch-strategymerge

ä
qosClass˝"ÔThe Quality of Service (QOS) classification assigned to the pod based on resource requirements See PodQOSClass type for available QOS classes More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-qos/#quality-of-service-classes≤
string
v
reasonl"_A brief CamelCase message indicating details about why the pod is in this state. e.g. 'Evicted'≤
string
´
resize†"íStatus of resources resize desired for pod's containers. It is empty if no resources resize is pending. Any changes to container resources will automatically set this to "Proposed" Deprecated: Resize status is moved to two pod conditions PodResizePending and PodResizeInProgress. PodResizePending will track states where the spec has been resized, but the Kubelet has not yet allocated the resources. PodResizeInProgress will track in-progress resizes, and should be present whenever allocated resources != acknowledged resources.≤
string
™
resourceClaimStatusesê"Status of resource claims.≤
array∫;
9
7#/definitions/io.k8s.api.core.v1.PodResourceClaimStatus˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙2
x-kubernetes-patch-strategymerge,retainKeys

Í
	resources‹
5#/definitions/io.k8s.api.core.v1.ResourceRequirements"¢Resources represents the compute resource requests and limits that have been applied at the pod level if pod-level requests or limits are set in PodSpec.Resources
€
	startTimeÕ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"ëRFC 3339 date and time at which the object was acknowledged by the Kubelet. This is before the Kubelet pulled the container image(s) for the pod.
ô
volumeHealthà"xvolumeHealth contains node-reported health for each volume the pod is using. Populated by the kubelet on the pod's node.≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.PodVolumeHealth˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap

∑
"io.k8s.api.core.v1.PodTemplateSpecê"QPodTemplateSpec describes the data a pod should have when created from a template≤
object Æ
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
÷
specÕ
(#/definitions/io.k8s.api.core.v1.PodSpec"†Specification of the desired behavior of the pod. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
µ
"io.k8s.api.core.v1.PodVolumeHealthé"xPodVolumeHealth contains health information for a volume used by a pod, reported by the CSI node plugin via the kubelet.öname≤
object ˛
ù
healthConditionsà"êconditions is the set of adverse conditions reported by the CSI node plugin for this volume on this node. At most 16 conditions may be reported.≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.VolumeHealthCondition˙2
x-kubernetes-list-map-keys- status
- reason
˙ 
x-kubernetes-list-typemap
˙)
x-kubernetes-patch-merge-key	status
˙'
x-kubernetes-patch-strategymerge

ö
lastTransitionTimeÉ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"HlastTransitionTime is when the current set of conditions first appeared.
?
name7"*name matches an entry in pod.spec.volumes.≤
string
‡
io.k8s.api.core.v1.PortStatusæ";PortStatus represents the error condition of a service portöportöprotocol≤
object ‡
Ÿ
errorœ"¡Error is to record the problem with the service port The format of the error shall comply with the following rules: - built-in error values shall be specified in this file and those shall use
  CamelCase names
- cloud provider specific error values must have names that comply with the
  format foo.example.com/CamelCase.≤
string
i
portaint32"LPort is the port number of the service port of which status is recorded here≤	
integer
ñ
protocolâ"|Protocol is the protocol of the service port of which status is recorded here The supported values are: "TCP", "UDP", "SCTP"≤
string
†
'io.k8s.api.core.v1.PortworxVolumeSourceÙ";PortworxVolumeSource represents a Portworx volume resource.övolumeID≤
object ù
Õ
fsType¬"¥fSType represents the filesystem type to mount Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs". Implicitly inferred to be "ext4" if unspecified.≤
string
Å
readOnlyu"greadOnly defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
G
volumeID;".volumeID uniquely identifies a Portworx volume≤
string
Ç
*io.k8s.api.core.v1.PreferredSchedulingTerm”"ÆAn empty preferred scheduling term matches all objects with implicit weight 0 (i.e. it's a no-op). A null preferred scheduling term matches no objects (i.e. is also a no-op).öweightö
preference≤
object ˝
Ç

preferencet
1#/definitions/io.k8s.api.core.v1.NodeSelectorTerm"?A node selector term, associated with the corresponding weight.
v
weightlint32"WWeight associated with matching the corresponding nodeSelectorTerm, in the range 1-100.≤	
integer
Â
io.k8s.api.core.v1.Probe»"ÄProbe describes a health check to be performed against a container to determine whether it is alive or ready to receive traffic.≤
object ∂
l
execd
+#/definitions/io.k8s.api.core.v1.ExecAction"5Exec specifies a command to execute in the container.
ß
failureThresholdíint32"}Minimum consecutive failures for the probe to be considered failed after having succeeded. Defaults to 3. Minimum value is 1.≤	
integer
`
grpcX
+#/definitions/io.k8s.api.core.v1.GRPCAction")GRPC specifies a GRPC HealthCheckRequest.
n
httpGetc
.#/definitions/io.k8s.api.core.v1.HTTPGetAction"1HTTPGet specifies an HTTP GET request to perform.
‚
initialDelaySeconds int32"¥Number of seconds after the container has started before liveness probes are initiated. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#container-probes≤	
integer
}
periodSecondslint32"WHow often (in seconds) to perform the probe. Default to 10 seconds. Minimum value is 1.≤	
integer
Œ
successThresholdπint32"£Minimum consecutive successes for the probe to be considered successful after having failed. Defaults to 1. Must be 1 for liveness and startup. Minimum value is 1.≤	
integer
p
	tcpSocketc
0#/definitions/io.k8s.api.core.v1.TCPSocketAction"/TCPSocket specifies a connection to a TCP port.
Ω
terminationGracePeriodSecondsõint64"ÖOptional duration in seconds the pod needs to terminate gracefully upon probe failure. The grace period is the duration in seconds after the processes running in the pod are sent a termination signal and the time when the processes are forcibly halted with a kill signal. Set this value longer than the expected cleanup time for your process. If this value is nil, the pod's terminationGracePeriodSeconds will be used. Otherwise, this value overrides the value provided by the pod spec. Value must be non-negative integer. The value zero indicates stop immediately via the kill signal (no opportunity to shut down). This is a beta field and requires enabling ProbeTerminationGracePeriod feature gate. Minimum value is 1. spec.terminationGracePeriodSeconds is used if unset.≤	
integer
‚
timeoutSecondsœint32"πNumber of seconds after which the probe times out. Defaults to 1 second. Minimum value is 1. More info: https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle#container-probes≤	
integer
∏
(io.k8s.api.core.v1.ProjectedVolumeSourceã"$Represents a projected volume source≤
object ÷
‚
defaultMode“int32"ºdefaultMode are the mode bits used to set permissions on created files by default. Must be an octal value between 0000 and 0777 or a decimal value between 0 and 511. YAML accepts both octal and decimal values, JSON requires decimal values for mode bits. Directories within the path are not affected by this setting. This might be in conflict with other options that affect the file mode, like fsGroup, and the result can be other mode bits set.≤	
integer
ü
defaultUserèint64"˘defaultUser is Optional: The owner UID of the created files by default. The defaultUser field is only used as a fallback when the item-level user field is unset. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
Ã
sources¿"Vsources is the list of volume projections. Each entry in this list handles one source.≤
array∫5
3
1#/definitions/io.k8s.api.core.v1.VolumeProjection˙#
x-kubernetes-list-type	atomic

‚
&io.k8s.api.core.v1.QuobyteVolumeSource∑"áRepresents a Quobyte mount that lasts the lifetime of a pod. Quobyte volumes do not support ownership management or SELinux relabeling.öregistryövolume≤
object ä
G
group>"1group to map volume access to Default is no group≤
string
Ç
readOnlyv"hreadOnly here will force the Quobyte volume to be mounted with read-only permissions. Defaults to false.≤	
boolean
·
registry‘"∆registry represents a single or multiple Quobyte Registry services specified as a string as host:port pair (multiple entries are separated with commas) which acts as the central registry for volumes≤
string
ú
tenantë"Étenant owning the given Quobyte volume in the Backend Used with dynamically provisioned Quobyte volumes, value is set by the plugin≤
string
Q
userI"<user to map volume access to Defaults to serivceaccount user≤
string
d
volumeZ"Mvolume is a string that references an already created Quobyte volume by name.≤
string
ÿ
,io.k8s.api.core.v1.RBDPersistentVolumeSourceß"àRepresents a Rados Block Device mount that lasts the lifetime of a pod. RBD volumes support ownership management and SELinux relabeling.ömonitorsöimage≤
object ˙
¡
fsType∂"®fsType is the filesystem type of the volume that you want to mount. Tip: Ensure that the filesystem type is supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://kubernetes.io/docs/concepts/storage/volumes#rbd≤
string
{
imager"eimage is the rados image name. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
´
keyringü"ëkeyring is the path to key ring for RBDUser. Default is /etc/ceph/keyring. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
¿
monitors≥"qmonitors is a collection of Ceph monitors. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

â
poolÄ"spool is the rados pool name. Default is rbd. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
¥
readOnlyß"òreadOnly here will force the ReadOnly setting in VolumeMounts. Defaults to false. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤	
boolean
Ù
	secretRefÊ
0#/definitions/io.k8s.api.core.v1.SecretReference"±secretRef is name of the authentication secret for RBDUser. If provided overrides keyring. Default is nil. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it
ã
userÇ"uuser is the rados user name. Default is admin. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
”
"io.k8s.api.core.v1.RBDVolumeSource¨"àRepresents a Rados Block Device mount that lasts the lifetime of a pod. RBD volumes support ownership management and SELinux relabeling.ömonitorsöimage≤
object ˇ
¡
fsType∂"®fsType is the filesystem type of the volume that you want to mount. Tip: Ensure that the filesystem type is supported by the host operating system. Examples: "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified. More info: https://kubernetes.io/docs/concepts/storage/volumes#rbd≤
string
{
imager"eimage is the rados image name. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
´
keyringü"ëkeyring is the path to key ring for RBDUser. Default is /etc/ceph/keyring. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
¿
monitors≥"qmonitors is a collection of Ceph monitors. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

â
poolÄ"spool is the rados pool name. Default is rbd. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
¥
readOnlyß"òreadOnly here will force the ReadOnly setting in VolumeMounts. Defaults to false. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤	
boolean
˘
	secretRefÎ
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"±secretRef is name of the authentication secret for RBDUser. If provided overrides keyring. Default is nil. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it
ã
userÇ"uuser is the rados user name. Default is admin. More info: https://examples.k8s.io/volumes/rbd/README.md#how-to-use-it≤
string
Ó
 io.k8s.api.core.v1.ResourceClaim…"=ResourceClaim references one entry in PodSpec.ResourceClaims.öname≤
object Ù
±
name®"öName must match the name of one entry in pod.spec.resourceClaims of the Pod where this field is used. It makes that resource available inside a container.≤
string
Ω
request±"£Request is the name chosen for a request in the referenced claim. If empty, everything from the claim is made available, otherwise only the result of this request.≤
string
Ì
(io.k8s.api.core.v1.ResourceFieldSelector¿"ZResourceFieldSelector represents container resources (cpu, memory) and their output formatöresource≤
object •
Y
containerNameH";Container name: required for volumes, optional for env vars≤
string
ê
divisorÑ
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity"ESpecifies the output format of the exposed resources, defaults to "1"
5
resource)"Required: resource to select≤
string˙"
x-kubernetes-map-type	atomic

Ã
!io.k8s.api.core.v1.ResourceHealth¶"èResourceHealth represents the health of a resource. It has the latest device health information. This is a part of KEP https://kep.k8s.io/4680.ö
resourceID≤
object ¯
Î
health‡"“Health of the resource. can be one of:
 - Healthy: operates as normal
 - Unhealthy: reported unhealthy. We consider this a temporary health issue
              since we do not have a mechanism today to distinguish
              temporary and permanent issues.
 - Unknown: The status cannot be determined.
            For example, Device Plugin got unregistered and hasn't been re-registered since.

In future we may want to introduce the PermanentlyUnhealthy Status.≤
string
à
message¸"ÓMessage provides human-readable context for Health (e.g. "ECC error count exceeded threshold"). This field is populated by the kubelet when ResourceHealthStatusMessage is enabled if the DRA plugin returns a message, and is null otherwise.≤
string
}

resourceIDo"bResourceID is the unique identifier of the resource. See the ResourceID type for more information.≤
string
£	
'io.k8s.api.core.v1.ResourceRequirements˜"AResourceRequirements describes the compute resource requirements.≤
object •
ˇ
claimsÙ"ÂClaims lists the names of resources, defined in spec.resourceClaims, that are used by this container.

This field depends on the DynamicResourceAllocation feature gate.

This field is immutable. It can only be set for containers.≤
array∫2
0
.#/definitions/io.k8s.api.core.v1.ResourceClaim˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap

ˆ
limitsÎ"õLimits describes the maximum amount of compute resources allowed. More info: https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
ß
requestsö" Requests describes the minimum amount of compute resources required. If Requests is omitted for a container, it defaults to Limits if that is explicitly specified, otherwise to an implementation-defined value. Requests cannot exceed Limits. More info: https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
·

!io.k8s.api.core.v1.ResourceStatusª
"MResourceStatus represents the status of a single resource allocated to a Pod.öname≤
object ÷	
Ç
name˘"ÎName of the resource. Must be unique within the pod and in case of non-DRA resource, match one of the resources from the pod spec. For DRA resources, the value must be "claim:<claim_name>/<request>" when container.resources.claims[*].request is set or "claim:<claim_name>" when container.resources.claims[*].request is empty. For DRA-backed extended resources, "claim:<claim_name>/<request>" is used when the claim name and request name are recorded in pod.status.extendedResourceClaimStatus. When this status is reported about a container, the "claim_name" and "request" must match one of the claims of this container.≤
string
Œ
	resources¿"™List of unique resources health. Each element in the list contains an unique resource ID and its health. At a minimum, for the lifetime of a Pod, resource ID must uniquely identify the resource allocated to the Pod on the Node. If other Pod on the same Node reports the status with the same resource ID, it must be the same resource they share. See ResourceID type definition for a specific format it has in various use cases.≤
array∫3
1
/#/definitions/io.k8s.api.core.v1.ResourceHealth˙-
x-kubernetes-list-map-keys- resourceID
˙ 
x-kubernetes-list-typemap

º
!io.k8s.api.core.v1.SELinuxOptionsñ"<SELinuxOptions are the labels to be applied to the container≤
object …
Q
levelH";Level is SELinux level label that applies to the container.≤
string
P
roleH";Role is a SELinux role label that applies to the container.≤
string
P
typeH";Type is a SELinux type label that applies to the container.≤
string
P
userH";User is a SELinux user label that applies to the container.≤
string
È
0io.k8s.api.core.v1.ScaleIOPersistentVolumeSource¥"DScaleIOPersistentVolumeSource represents a persistent ScaleIO volumeögatewayösystemö	secretRef≤
object ¿

Æ
fsType£"ïfsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Default is "xfs"≤
string
O
gatewayD"7gateway is the host address of the ScaleIO API Gateway.≤
string
z
protectionDomainf"YprotectionDomain is the name of the ScaleIO Protection Domain for the configured storage.≤
string
Å
readOnlyu"greadOnly defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
À
	secretRefΩ
0#/definitions/io.k8s.api.core.v1.SecretReference"àsecretRef references to the secret for ScaleIO user and other sensitive information. If this is not provided, Login operation will fail.
r

sslEnabledd"VsslEnabled is the flag to enable/disable SSL communication with Gateway, default false≤	
boolean
ü
storageModeè"ÅstorageMode indicates whether the storage for a volume should be ThickProvisioned or ThinProvisioned. Default is ThinProvisioned.≤
string
j
storagePool["NstoragePool is the ScaleIO Storage Pool associated with the protection domain.≤
string
Y
systemO"Bsystem is the name of the storage system as configured in ScaleIO.≤
string
ê

volumeNameÅ"tvolumeName is the name of a volume already created in the ScaleIO system that is associated with this volume source.≤
string
—
&io.k8s.api.core.v1.ScaleIOVolumeSource¶":ScaleIOVolumeSource represents a persistent ScaleIO volumeögatewayösystemö	secretRef≤
object º

Ø
fsType§"ñfsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Default is "xfs".≤
string
O
gatewayD"7gateway is the host address of the ScaleIO API Gateway.≤
string
z
protectionDomainf"YprotectionDomain is the name of the ScaleIO Protection Domain for the configured storage.≤
string
Å
readOnlyu"greadOnly Defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
–
	secretRef¬
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"àsecretRef references to the secret for ScaleIO user and other sensitive information. If this is not provided, Login operation will fail.
h

sslEnabledZ"LsslEnabled Flag enable/disable SSL communication with Gateway, default false≤	
boolean
ü
storageModeè"ÅstorageMode indicates whether the storage for a volume should be ThickProvisioned or ThinProvisioned. Default is ThinProvisioned.≤
string
j
storagePool["NstoragePool is the ScaleIO Storage Pool associated with the protection domain.≤
string
Y
systemO"Bsystem is the name of the storage system as configured in ScaleIO.≤
string
ê

volumeNameÅ"tvolumeName is the name of a volume already created in the ScaleIO system that is associated with this volume source.≤
string
ã
!io.k8s.api.core.v1.SeccompProfileÂ"fSeccompProfile defines a pod/container's seccomp profile settings. Only one profile source may be set.ötype≤
object Ú
Œ
localhostProfileπ"´localhostProfile indicates a profile defined in a file on the node should be used. The profile must be preconfigured on the node to work. Must be a descending path, relative to the kubelet's configured seccomp profile location. Must be set if type is "Localhost". Must NOT be set for any other type.≤
string
û
typeï"átype indicates which kind of seccomp profile will be applied. Valid options are:

Localhost - a profile defined in a file on the node should be used. RuntimeDefault - the container runtime default profile should be used. Unconfined - no profile should be applied.≤
string˙r
x-kubernetes-unions[Y- discriminator: type
  fields-to-discriminateBy:
    localhostProfile: LocalhostProfile

ˇ
io.k8s.api.core.v1.Secret·"ÇSecret holds secret data of a certain type. The total bytes of the values in the Data field must be less than MaxSecretSize bytes.≤
object ¸
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
Œ
data≈"°Data contains the secret data. Each key must consist of alphanumeric characters, '-', '_' or '.'. The serialized form of the secret data is a base64 encoded string, representing the arbitrary (possibly non-string) data value here. Described in https://tools.ietf.org/html/rfc4648#section-4™
byte≤
string≤
object
Â
	immutable◊"»Immutable, if set to true, ensures that data stored in the Secret cannot be updated (only object metadata can be modified). If not set to true, the field can be modified at any time. Defaulted to nil.≤	
boolean
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
 

stringDataª"ùstringData allows specifying non-binary secret data in string form. It is provided as a write-only input field for convenience. All keys and values are merged into the data field on write, overwriting any existing values. The stringData field is never output when reading from the API.™
≤
string≤
object
°
typeò"äUsed to facilitate programmatic handling of secret data. More info: https://kubernetes.io/docs/concepts/configuration/secret/#secret-types≤
string˙N
x-kubernetes-group-version-kind+)- group: ""
  kind: Secret
  version: v1

Ï
"io.k8s.api.core.v1.SecretEnvSource≈"πSecretEnvSource selects a Secret to populate the environment variables with.

The contents of the target Secret's Data field will represent the key-value pairs as environment variables.≤
object ˙
±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
D
optional8"*Specify whether the Secret must be defined≤	
boolean
Ó
$io.k8s.api.core.v1.SecretKeySelector≈",SecretKeySelector selects a key of a Secret.ökey≤
object ›
V
keyO"BThe key of the secret to select from.  Must be a valid secret key.≤
string
±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
O
optionalC"5Specify whether the Secret or its key must be defined≤	
boolean˙"
x-kubernetes-map-type	atomic

´	
io.k8s.api.core.v1.SecretListâ	"SecretList is a list of Secret.öitems≤
object ¸
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
™
items†"fItems is a list of secret objects. More info: https://kubernetes.io/docs/concepts/configuration/secret≤
array∫+
)
'#/definitions/io.k8s.api.core.v1.Secret
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙R
x-kubernetes-group-version-kind/-- group: ""
  kind: SecretList
  version: v1

Æ

#io.k8s.api.core.v1.SecretProjectionÜ
"çAdapts a secret into a projected volume.

The contents of the target Secret's Data field will be presented in a projected volume as files using the keys in the Data field as the file names. Note that this is identical to a secret volume source without the default mode.≤
object Á
–
items∆"‚items if unspecified, each key-value pair in the Data field of the referenced Secret will be projected into the volume as a file whose name is the key and content is the value. If specified, the listed keys will be projected into the specified paths, and unlisted keys will not be present. If a key is specified which is not present in the Secret, the volume setup will error unless it is marked optional. Paths must be relative and may not contain the '..' path or start with '..'.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.KeyToPath˙#
x-kubernetes-list-type	atomic

±
name®"öName of the referent. This field is effectively required, but due to backwards compatibility is allowed to be empty. Instances of this type with an empty value here are almost certainly wrong. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
^
optionalR"Doptional field specify whether the Secret or its key must be defined≤	
boolean
Ö
"io.k8s.api.core.v1.SecretReferenceﬁ"lSecretReference represents a Secret Reference. It has enough information to retrieve secret in any namespace≤
object º
V
nameN"Aname is unique within a namespace to reference a secret resource.≤
string
b
	namespaceU"Hnamespace defines the space within which the secret name must be unique.≤
string˙"
x-kubernetes-map-type	atomic

§
%io.k8s.api.core.v1.SecretVolumeSource˙"ÌAdapts a Secret into a volume.

The contents of the target Secret's Data field will be presented in a volume as files using the keys in the Data field as the file names. Secret volumes support ownership management and SELinux relabeling.≤
object ˚
˘
defaultModeÈint32"”defaultMode is Optional: mode bits used to set permissions on created files by default. Must be an octal value between 0000 and 0777 or a decimal value between 0 and 511. YAML accepts both octal and decimal values, JSON requires decimal values for mode bits. Defaults to 0644. Directories within the path are not affected by this setting. This might be in conflict with other options that affect the file mode, like fsGroup, and the result can be other mode bits set.≤	
integer
ü
defaultUserèint64"˘defaultUser is Optional: The owner UID of the created files by default. The defaultUser field is only used as a fallback when the item-level user field is unset. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
–
items∆"‚items If unspecified, each key-value pair in the Data field of the referenced Secret will be projected into the volume as a file whose name is the key and content is the value. If specified, the listed keys will be projected into the specified paths, and unlisted keys will not be present. If a key is specified which is not present in the Secret, the volume setup will error unless it is marked optional. Paths must be relative and may not contain the '..' path or start with '..'.≤
array∫.
,
*#/definitions/io.k8s.api.core.v1.KeyToPath˙#
x-kubernetes-list-type	atomic

_
optionalS"Eoptional field specify whether the Secret or its keys must be defined≤	
boolean
¶

secretNameó"âsecretName is the name of the secret in the pod's namespace to use. More info: https://kubernetes.io/docs/concepts/storage/volumes#secret≤
string
„ 
"io.k8s.api.core.v1.SecurityContextº "‹SecurityContext holds security configuration that will be applied to a container. Some fields are present in both SecurityContext and PodSecurityContext.  When both are set, the values in SecurityContext take precedence.≤
object Œ
ñ
allowPrivilegeEscalation˘"ÍAllowPrivilegeEscalation controls whether a process can gain more privileges than its parent process. This bool directly controls if the no_new_privs flag will be set on the container process. AllowPrivilegeEscalation is true always when the container is: 1) run as Privileged 2) has CAP_SYS_ADMIN Note that this field cannot be set when spec.os.name is windows.≤	
boolean
Ö
appArmorProfileÒ
0#/definitions/io.k8s.api.core.v1.AppArmorProfile"ºappArmorProfile is the AppArmor options to use by this container. If set, this profile overrides the pod's appArmorProfile. Note that this field cannot be set when spec.os.name is windows.
á
capabilitiesˆ
-#/definitions/io.k8s.api.core.v1.Capabilities"ƒThe capabilities to add/drop when running containers. Defaults to the default set of capabilities granted by the container runtime. Note that this field cannot be set when spec.os.name is windows.
Ê

privileged◊"»Run container in privileged mode. Processes in privileged containers are essentially equivalent to root on the host. Defaults to false. Note that this field cannot be set when spec.os.name is windows.≤	
boolean
å
	procMount˛"procMount denotes the type of proc mount to use for the containers. The default value is Default which uses the container runtime defaults for readonly paths and masked paths. Note that this field cannot be set when spec.os.name is windows.≤
string
¥
readOnlyRootFilesystemô"äWhether this container has a read-only root filesystem. Default is false. Note that this field cannot be set when spec.os.name is windows.≤	
boolean
‘

runAsGroup≈int64"ØThe GID to run the entrypoint of the container process. Uses runtime default if unset. May also be set in PodSecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence. Note that this field cannot be set when spec.os.name is windows.≤	
integer
Ω
runAsNonRoot¨"ùIndicates that the container must run as a non-root user. If true, the Kubelet will validate the image at runtime to ensure that it does not run as UID 0 (root) and fail to start the container if it does. If unset or false, no such validation will be performed. May also be set in PodSecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence.≤	
boolean
Ò
	runAsUser„int64"ÕThe UID to run the entrypoint of the container process. Defaults to user specified in image metadata if unspecified. May also be set in PodSecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence. Note that this field cannot be set when spec.os.name is windows.≤	
integer
µ
seLinuxOptions¢
/#/definitions/io.k8s.api.core.v1.SELinuxOptions"ÓThe SELinux context to be applied to the container. If unspecified, the container runtime will allocate a random SELinux context for each container.  May also be set in PodSecurityContext.  If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence. Note that this field cannot be set when spec.os.name is windows.
®
seccompProfileï
/#/definitions/io.k8s.api.core.v1.SeccompProfile"·The seccomp options to use by this container. If seccomp options are provided at both the pod & container level, the container options override the pod options. Note that this field cannot be set when spec.os.name is windows.
É
windowsOptions
>#/definitions/io.k8s.api.core.v1.WindowsSecurityContextOptions"≠The Windows specific settings applied to all containers. If unspecified, the options from the PodSecurityContext will be used. If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence. Note that this field cannot be set when spec.os.name is linux.
Ö
io.k8s.api.core.v1.ServiceÊ"ÁService is a named abstraction of software service (for example, mysql) consisting of local port (for example 3306) that the proxy listens on, and the selector that determines which pods will answer requests sent through the proxy.≤
object õ

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
≈
specº
,#/definitions/io.k8s.api.core.v1.ServiceSpec"ãSpec defines the behavior of a service. https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
˛
statusÛ
.#/definitions/io.k8s.api.core.v1.ServiceStatus"¿Most recently observed status of the service. Populated by the system. Read-only. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙O
x-kubernetes-group-version-kind,*- group: ""
  kind: Service
  version: v1

π
!io.k8s.api.core.v1.ServiceAccountì"∫ServiceAccount binds together: * a name, understood by users, and perhaps by peripheral systems, for an identity * a principal that can be authenticated and authorized * a set of secrets≤
object Ó
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
◊
automountServiceAccountToken∂"ßAutomountServiceAccountToken indicates whether pods running as this service account should have an API token automatically mounted. Can be overridden at the pod level.≤	
boolean
ã
imagePullSecretsˆ"áImagePullSecrets is a list of references to secrets in the same namespace to use for pulling any images in pods that reference this ServiceAccount. ImagePullSecrets are distinct from Secrets because Secrets can be mounted in the pod, but ImagePullSecrets are only accessed by the kubelet. More info: https://kubernetes.io/docs/concepts/containers/images/#specifying-imagepullsecrets-on-a-pod≤
array∫9
7
5#/definitions/io.k8s.api.core.v1.LocalObjectReference˙#
x-kubernetes-list-type	atomic

π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
“
metadata≈
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
±
secrets•"¿Secrets is a list of the secrets in the same namespace that pods running using this ServiceAccount are allowed to use. Pods are only limited to this list if this service account has a "kubernetes.io/enforce-mountable-secrets" annotation set to "true". The "kubernetes.io/enforce-mountable-secrets" annotation is deprecated since v1.32. Prefer separate namespaces to isolate access to mounted secrets. This field should not be used to find auto-generated service account token secrets for use outside of pods. Instead, tokens can be requested directly using the TokenRequest API, or service account token secrets can be manually created. More info: https://kubernetes.io/docs/concepts/configuration/secret≤
array∫4
2
0#/definitions/io.k8s.api.core.v1.ObjectReference˙'
x-kubernetes-list-map-keys	- name
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyname
˙'
x-kubernetes-patch-strategymerge
˙V
x-kubernetes-group-version-kind31- group: ""
  kind: ServiceAccount
  version: v1

Î	
%io.k8s.api.core.v1.ServiceAccountList¡	"6ServiceAccountList is a list of ServiceAccount objectsöitems≤
object ï
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
√
itemsπ"wList of ServiceAccounts. More info: https://kubernetes.io/docs/tasks/configure-pod-container/configure-service-account/≤
array∫3
1
/#/definitions/io.k8s.api.core.v1.ServiceAccount
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙Z
x-kubernetes-group-version-kind75- group: ""
  kind: ServiceAccountList
  version: v1

Ó

0io.k8s.api.core.v1.ServiceAccountTokenProjectionπ
"ÏServiceAccountTokenProjection represents a projected service account token volume. This projection can be used to insert a service account token into the pods runtime filesystem for use against APIs (Kubernetes API Server or otherwise).öpath≤
object ¥
í
audienceÖ"˜audience is the intended audience of the token. A recipient of a token must identify itself with an identifier specified in the audience of the token, and otherwise should reject the token. The audience defaults to the identifier of the apiserver.≤
string
π
expirationSeconds£int64"çexpirationSeconds is the requested duration of validity of the service account token. As the token approaches expiration, the kubelet volume plugin will proactively rotate the service account token. The kubelet will start trying to rotate the token if the token is older than 80 percent of its time to live or if the token is older than 24 hours.Defaults to 1 hour and must be at least 10 minutes.≤	
integer
h
path`"Spath is the path relative to the mount point of the file to project the token into.≤
string
ˆ
userÌint64"◊user is Optional: The owner UID of the created file. If specified, the item-level user field takes precedence over defaultUser. (Alpha) This field requires the AtomicWriteVolumeUserFields feature gate to be enabled.≤	
integer
‹
io.k8s.api.core.v1.ServiceListπ"%ServiceList holds a list of services.öitems≤
object •
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
T
itemsK"List of services≤
array∫,
*
(#/definitions/io.k8s.api.core.v1.Service
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds˙S
x-kubernetes-group-version-kind0.- group: ""
  kind: ServiceList
  version: v1

“
io.k8s.api.core.v1.ServicePortØ"3ServicePort contains information on service's port.öport≤
object ‰
â
appProtocol˘"ÎThe application protocol for this port. This is used as a hint for implementations to offer richer behavior for protocols that they understand. This field follows standard Kubernetes label syntax. Valid values are either:

* Un-prefixed protocol names - reserved for IANA standard service names (as per RFC-6335 and https://www.iana.org/assignments/service-names).

* Kubernetes-defined prefixed names:
  * 'kubernetes.io/h2c' - HTTP/2 prior knowledge over cleartext as described in https://www.rfc-editor.org/rfc/rfc9113.html#name-starting-http-2-with-prior-
  * 'kubernetes.io/ws'  - WebSocket over cleartext as described in https://www.rfc-editor.org/rfc/rfc6455
  * 'kubernetes.io/wss' - WebSocket over TLS as described in https://www.rfc-editor.org/rfc/rfc6455

* Other protocols should use implementation-defined prefixed names such as mycompany.com/my-custom-protocol.≤
string
≤
name©"õThe name of this port within the service. This must be a DNS_LABEL. All ports within a ServiceSpec must have unique names. When considering the endpoints for a Service, this must match the 'name' field in the EndpointPort. Optional if only one ServicePort is defined on this service.≤
string
Ç
nodePortıint32"ﬂThe port on each node on which this service is exposed when type is NodePort or LoadBalancer.  Usually assigned by the system. If a value is specified, in-range, and not in use it will be used, otherwise the operation will fail.  If not specified, a port will be allocated if this Service requires one.  If this field is specified when creating a Service which does not need it, creation will fail. This field will be wiped when updating a Service to no longer need it (e.g. changing type from NodePort to ClusterIP). More info: https://kubernetes.io/docs/concepts/services-networking/service/#type-nodeport≤	
integer
K
portCint32".The port that will be exposed by this service.≤	
integer
j
protocol^"QThe IP protocol for this port. Supports "TCP", "UDP", and "SCTP". Default is TCP.≤
string
‚

targetPort”
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"ëNumber or name of the port to access on the pods targeted by the service. Number must be in the range 1 to 65535. Name must be an IANA_SVC_NAME. If this is a string, it will be looked up as a named port in the target Pod's container ports. If this is not specified, the value of the 'port' field is used (an identity map). This field is ignored for services with clusterIP=None, and should be omitted or set equal to the 'port' field. More info: https://kubernetes.io/docs/concepts/services-networking/service/#defining-a-service
ºh
io.k8s.api.core.v1.ServiceSpecôh"FServiceSpec describes the attributes that a user creates on a service.≤
object ¬g
ã
allocateLoadBalancerNodePortsÈ"⁄allocateLoadBalancerNodePorts defines if NodePorts will be automatically allocated for services with type LoadBalancer.  Default is "true". It may be set to "false" if the cluster load-balancer does not rely on NodePorts.  If the caller requests specific NodePorts (by specifying a value), those requests will be respected, regardless of this field. This field may only be set for services with type LoadBalancer and will be cleared if the type is changed to any other type.≤	
boolean
·
	clusterIP”"≈clusterIP is the IP address of the service and is usually assigned randomly. If an address is specified manually, is in-range (as per system configuration), and is not in use, it will be allocated to the service; otherwise creation of the service will fail. This field may not be changed through updates unless the type field is also being changed to ExternalName (which requires this field to be blank) or the type field is being changed from ExternalName (in which case this field may optionally be specified, as describe above).  Valid values are "None", empty string (""), or a valid IP address. Setting this to "None" makes a "headless service" (no virtual IP), which is useful when direct endpoint connections are preferred and proxying is not required.  Only applies to types ClusterIP, NodePort, and LoadBalancer. If this field is specified when creating a Service of type ExternalName, creation will fail. This field will be wiped when updating a Service to type ExternalName. More info: https://kubernetes.io/docs/concepts/services-networking/service/#virtual-ips-and-service-proxies≤
string
¬

clusterIPs≥"ClusterIPs is a list of IP addresses assigned to this service, and are usually assigned randomly.  If an address is specified manually, is in-range (as per system configuration), and is not in use, it will be allocated to the service; otherwise creation of the service will fail. This field may not be changed through updates unless the type field is also being changed to ExternalName (which requires this field to be empty) or the type field is being changed from ExternalName (in which case this field may optionally be specified, as describe above).  Valid values are "None", empty string (""), or a valid IP address.  Setting this to "None" makes a "headless service" (no virtual IP), which is useful when direct endpoint connections are preferred and proxying is not required.  Only applies to types ClusterIP, NodePort, and LoadBalancer. If this field is specified when creating a Service of type ExternalName, creation will fail. This field will be wiped when updating a Service to type ExternalName.  If this field is not specified, it will be initialized from the clusterIP field.  If this field is specified, clients must ensure that clusterIPs[0] and clusterIP have the same value.

This field may hold a maximum of two entries (dual-stack IPs, in either order). These IPs must correspond to the values of the ipFamilies field. Both clusterIPs and ipFamilies are governed by the ipFamilyPolicy field. More info: https://kubernetes.io/docs/concepts/services-networking/service/#virtual-ips-and-service-proxies≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ò
externalIPsà"≈externalIPs is a list of IP addresses for which nodes in the cluster will also accept traffic for this service.  These IPs are not managed by Kubernetes.  The user is responsible for ensuring that traffic arrives at a node with this IP.  A common example is external load-balancers that are not part of the Kubernetes system.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

∏
externalNameß"ôexternalName is the external reference that discovery mechanisms will return as an alias for this service (e.g. a DNS CNAME record). No proxying will be involved.  Must be a lowercase RFC-1123 hostname (https://tools.ietf.org/html/rfc1123) and requires `type` to be "ExternalName".≤
string
◊
externalTrafficPolicyΩ"ØexternalTrafficPolicy describes how nodes distribute service traffic they receive on one of the Service's "externally-facing" addresses (NodePorts, ExternalIPs, and LoadBalancer IPs). If set to "Local", the proxy will configure the service in a way that assumes that external load balancers will take care of balancing the service traffic between nodes, and so each node will deliver traffic only to the node-local endpoints of the service, without masquerading the client source IP. (Traffic mistakenly sent to a node with no endpoints will be dropped.) The default value, "Cluster", uses the standard behavior of routing to all endpoints evenly (possibly modified by topology and other features). Note that traffic sent to an External IP or LoadBalancer IP from within the cluster will always get "Cluster" semantics, but clients sending to a NodePort from within the cluster may need to take traffic policy into account when picking a node.≤
string
º
healthCheckNodePort§int32"éhealthCheckNodePort specifies the healthcheck nodePort for the service. This only applies when type is set to LoadBalancer and externalTrafficPolicy is set to Local. If a value is specified, is in-range, and is not in use, it will be used.  If not specified, a value will be automatically allocated.  External systems (e.g. load-balancers) can use this port to determine if a given node holds endpoints for this service or not.  If this field is specified when creating a Service which does not need it, creation will fail. This field will be wiped when updating a Service to no longer need it (e.g. changing type). This field cannot be updated once set.≤	
integer
œ
internalTrafficPolicyµ"ßInternalTrafficPolicy describes how nodes distribute service traffic they receive on the ClusterIP. If set to "Local", the proxy will assume that pods only want to talk to endpoints of the service on the same node as the pod, dropping the traffic if there are no local endpoints. The default value, "Cluster", uses the standard behavior of routing to all endpoints evenly (possibly modified by topology and other features).≤
string
ª

ipFamilies¨"ÈIPFamilies is a list of IP families (e.g. IPv4, IPv6) assigned to this service. This field is usually assigned automatically based on cluster configuration and the ipFamilyPolicy field. If this field is specified manually, the requested family is available in the cluster, and ipFamilyPolicy allows it, it will be used; otherwise creation of the service will fail. This field is conditionally mutable: it allows for adding or removing a secondary IP family, but it does not allow changing the primary IP family of the Service. Valid values are "IPv4" and "IPv6".  This field only applies to Services of types ClusterIP, NodePort, and LoadBalancer, and does apply to "headless" services. This field will be wiped when updating a Service to type ExternalName.

This field may hold a maximum of two entries (dual-stack families, in either order).  These families must correspond to the values of the clusterIPs field, if specified. Both clusterIPs and ipFamilies are governed by the ipFamilyPolicy field.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

‘
ipFamilyPolicy¡"≥IPFamilyPolicy represents the dual-stack-ness requested or required by this Service. If there is no value provided, then this field will be set to SingleStack. Services can be "SingleStack" (a single IP family), "PreferDualStack" (two IP families on dual-stack configured clusters or a single IP family on single-stack clusters), or "RequireDualStack" (two IP families on dual-stack configured clusters, otherwise fail). The ipFamilies and clusterIPs fields depend on the value of this field. This field will be wiped when updating a service to type ExternalName.≤
string
◊
loadBalancerClass¡"≥loadBalancerClass is the class of the load balancer implementation this Service belongs to. If specified, the value of this field must be a label-style identifier, with an optional prefix, e.g. "internal-vip" or "example.com/internal-vip". Unprefixed names are reserved for end-users. This field can only be set when the Service type is 'LoadBalancer'. If not set, the default load balancer implementation is used, today this is typically done through the cloud provider integration, but should apply for any default implementation. If set, it is assumed that a load balancer implementation is watching for Services with a matching class. Any default load balancer implementation (e.g. cloud providers) should ignore Services that set this field. This field can only be set when creating or updating a Service to type 'LoadBalancer'. Once set, it can not be changed. This field will be wiped when a service is updated to a non 'LoadBalancer' type.≤
string
á
loadBalancerIPÙ"ÊOnly applies to Service Type: LoadBalancer. This feature depends on whether the underlying cloud-provider supports specifying the loadBalancerIP when a load balancer is created. This field will be ignored if the cloud-provider does not support the feature. Deprecated: This field was under-specified and its meaning varies across implementations. Using it is non-portable and it may not support dual-stack. Users are encouraged to use implementation-specific annotations when available.≤
string
µ
loadBalancerSourceRangesò"’If specified and supported by the platform, this will restrict traffic through the cloud-provider load-balancer will be restricted to the specified client IPs. This field will be ignored if the cloud-provider does not support the feature." More info: https://kubernetes.io/docs/tasks/access-application-cluster/create-external-load-balancer/≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ï
portsã"üThe list of ports that are exposed by this service. More info: https://kubernetes.io/docs/concepts/services-networking/service/#virtual-ips-and-service-proxies≤
array∫0
.
,#/definitions/io.k8s.api.core.v1.ServicePort˙2
x-kubernetes-list-map-keys- port
- protocol
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyport
˙'
x-kubernetes-patch-strategymerge

¨
publishNotReadyAddressesè"ÄpublishNotReadyAddresses indicates that any agent which deals with endpoints for this Service should disregard any indications of ready/not-ready. The primary use case for setting this field is for a StatefulSet's Headless Service to propagate SRV DNS records for its Pods for the purpose of peer discovery. The Kubernetes controllers that generate Endpoints and EndpointSlice resources for Services interpret this to mean that all endpoints are considered "ready" even if the Pods themselves are not. Agents which consume only Kubernetes generated endpoints through the Endpoints or EndpointSlice resources can safely assume this behavior.≤	
boolean
–
selector√"ÄRoute service traffic to pods with label keys and values matching this selector. If empty or not present, the service is assumed to have an external process managing its endpoints, which Kubernetes will not modify. Only applies to types ClusterIP, NodePort, and LoadBalancer. Ignored if type is ExternalName. More info: https://kubernetes.io/docs/concepts/services-networking/service/™
≤
string≤
object˙"
x-kubernetes-map-type	atomic

•
sessionAffinityë"ÉSupports "ClientIP" and "None". Used to maintain session affinity. Enable client IP based session affinity. Must be ClientIP or None. Defaults to None. More info: https://kubernetes.io/docs/concepts/services-networking/service/#virtual-ips-and-service-proxies≤
string
ö
sessionAffinityConfigÄ
6#/definitions/io.k8s.api.core.v1.SessionAffinityConfig"FsessionAffinityConfig contains the configurations of session affinity.
©
trafficDistributionë"ÉTrafficDistribution offers a way to express preferences for how traffic is distributed to Service endpoints. Implementations can use this field as a hint, but are not required to guarantee strict adherence. If the field is not set, the implementation will apply its default routing strategy. If set to "PreferClose", implementations should prioritize endpoints that are in the same zone.≤
string
ã
typeÇ"Ùtype determines how the Service is exposed. Defaults to ClusterIP. Valid options are ExternalName, ClusterIP, NodePort, and LoadBalancer. "ClusterIP" allocates a cluster-internal IP address for load-balancing to endpoints. Endpoints are determined by the selector or if that is not specified, by manual construction of an Endpoints object or EndpointSlice objects. If clusterIP is "None", no virtual IP is allocated and the endpoints are published as a set of endpoints rather than a virtual IP. "NodePort" builds on ClusterIP and allocates a port on every node which routes to the same endpoints as the clusterIP. "LoadBalancer" builds on NodePort and creates an external load-balancer (if supported in the current cloud) which routes to the same endpoints as the clusterIP. "ExternalName" aliases this service to the specified externalName. Several other fields do not apply to ExternalName services. More info: https://kubernetes.io/docs/concepts/services-networking/service/#publishing-services-service-types≤
string
¢
 io.k8s.api.core.v1.ServiceStatus˝"9ServiceStatus represents the current status of a service.≤
object ≥
î

conditionsÖ"Current service state≤
array∫@
>
<#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Condition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keytype
˙'
x-kubernetes-patch-strategymerge

ô
loadBalancerà
3#/definitions/io.k8s.api.core.v1.LoadBalancerStatus"QLoadBalancer contains the current status of the load-balancer, if one is present.
ë
(io.k8s.api.core.v1.SessionAffinityConfig‰"HSessionAffinityConfig represents the configurations of session affinity.≤
object ã
à
clientIP|
/#/definitions/io.k8s.api.core.v1.ClientIPConfig"IclientIP contains the configurations of Client IP based session affinity.
∞
io.k8s.api.core.v1.SleepActionç"'SleepAction describes a "sleep" action.öseconds≤
object L
J
seconds?int64"*Seconds is the number of seconds to sleep.≤	
integer
˝	
2io.k8s.api.core.v1.StorageOSPersistentVolumeSource∆	"2Represents a StorageOS persistent volume resource.≤
object É	
Œ
fsType√"µfsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified.≤
string
Å
readOnlyu"greadOnly defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
 
	secretRefº
0#/definitions/io.k8s.api.core.v1.ObjectReference"ásecretRef specifies the secret to use for obtaining the StorageOS API credentials.  If not specified, default values will be attempted.
ã

volumeName}"pvolumeName is the human-readable name of the StorageOS volume.  Volume names are only unique within a namespace.≤
string
–
volumeNamespaceº"ÆvolumeNamespace specifies the scope of the volume within StorageOS.  If no namespace is specified then the Pod's namespace will be used.  This allows the Kubernetes name scoping to be mirrored within StorageOS for tighter integration. Set VolumeName to any name to override the default behaviour. Set to "default" if you are not using namespaces within StorageOS. Namespaces that do not pre-exist within StorageOS will be created.≤
string
¯	
(io.k8s.api.core.v1.StorageOSVolumeSourceÀ	"2Represents a StorageOS persistent volume resource.≤
object à	
Œ
fsType√"µfsType is the filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified.≤
string
Å
readOnlyu"greadOnly defaults to false (read/write). ReadOnly here will force the ReadOnly setting in VolumeMounts.≤	
boolean
œ
	secretRef¡
5#/definitions/io.k8s.api.core.v1.LocalObjectReference"ásecretRef specifies the secret to use for obtaining the StorageOS API credentials.  If not specified, default values will be attempted.
ã

volumeName}"pvolumeName is the human-readable name of the StorageOS volume.  Volume names are only unique within a namespace.≤
string
–
volumeNamespaceº"ÆvolumeNamespace specifies the scope of the volume within StorageOS.  If no namespace is specified then the Pod's namespace will be used.  This allows the Kubernetes name scoping to be mirrored within StorageOS for tighter integration. Set VolumeName to any name to override the default behaviour. Set to "default" if you are not using namespaces within StorageOS. Namespaces that do not pre-exist within StorageOS will be created.≤
string
 
io.k8s.api.core.v1.Sysctl¨"+Sysctl defines a kernel parameter to be setönameövalue≤
object b
.
name&"Name of a property to set≤
string
0
value'"Value of a property to set≤
string
ó
"io.k8s.api.core.v1.TCPSocketAction"=TCPSocketAction describes an action based on opening a socketöport≤
object õ
O
hostG":Optional: Host name to connect to, defaults to the pod IP.≤
string
«
portæ
=#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString"}Number or name of the port to access on the container. Number must be in the range 1 to 65535. Name must be an IANA_SVC_NAME.
”
io.k8s.api.core.v1.Taint∂"`The node this Taint is attached to has the "effect" on any pod that does not tolerate the Taint.ökeyöeffect≤
object ∂
†
effectï"áRequired. The effect of the taint on pods that do not tolerate the taint. Valid effects are NoSchedule, PreferNoSchedule and NoExecute.≤
string
D
key="0Required. The taint key to be applied to a node.≤
string
É
	timeAddedv
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time";TimeAdded represents the time at which the taint was added.
E
value<"/The taint value corresponding to the taint key.≤
string
≈
io.k8s.api.core.v1.Toleration£"çThe pod this Toleration is attached to tolerates any taint that matches the triple <key,value,effect> using the matching operator <operator>.≤
object Ñ

∏
effect≠"üEffect indicates the taint effect to match. Empty means match all taint effects. When specified, allowed values are NoSchedule, PreferNoSchedule and NoExecute.≤
string
”
keyÀ"ΩKey is the taint key that the toleration applies to. Empty means match all taint keys. If the key is empty, operator must be Exists; this combination means to match all values and all keys.≤
string
·
operator‘"∆Operator represents a key's relationship to the value. Valid operators are Exists, Equal, Lt, and Gt. Defaults to Equal. Exists is equivalent to wildcard for value, so that a pod can tolerate all taints of a particular category. Lt and Gt perform numeric comparisons (requires feature gate TaintTolerationComparisonOperators).≤
string
Á
tolerationSeconds—int64"ªTolerationSeconds represents the period of time the toleration (which must be of effect NoExecute, otherwise this field is ignored) tolerates the taint. By default, it is not set, which means tolerate the taint forever (do not evict). Zero and negative values will be treated as 0 (evict immediately) by the system.≤	
integer
¢
valueò"äValue is the taint value the toleration matches to. If the operator is Exists, the value should be empty, otherwise just a regular string.≤
string
Œ
3io.k8s.api.core.v1.TopologySelectorLabelRequirementñ"~A topology selector requirement is a selector that matches given label. This is an alpha feature and may change in the future.ökeyövalues≤
object ¯
?
key8"+The label key that the selector applies to.≤
string
¥
values©"gAn array of string values. One value must match the label to be selected. Each entry in Values is ORed.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

æ
'io.k8s.api.core.v1.TopologySelectorTermí"ëA topology selector term represents the result of label queries. A null or empty topology selector term matches no objects. The requirements of them are ANDed. It provides a subset of functionality as NodeSelectorTerm. This is an alpha feature and may change in the future.≤
object  
«
matchLabelExpressions≠"3A list of topology selector requirements by labels.≤
array∫E
C
A#/definitions/io.k8s.api.core.v1.TopologySelectorLabelRequirement˙#
x-kubernetes-list-type	atomic
˙"
x-kubernetes-map-type	atomic

æ.
+io.k8s.api.core.v1.TopologySpreadConstrainté."XTopologySpreadConstraint specifies how to spread matching pods among the given topology.ömaxSkewötopologyKeyöwhenUnsatisfiable≤
object ˘,
˚
labelSelectorÈ
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector"§LabelSelector is used to find matching pods. Pods that match this label selector are counted to determine the number of pods in their corresponding topology domain.
î
matchLabelKeysÅ"æMatchLabelKeys is a set of pod label keys to select the pods over which spreading will be calculated. The keys are used to lookup values from the incoming pod labels, those key-value labels are ANDed with labelSelector to select the group of existing pods over which spreading will be calculated for the incoming pod. The same key is forbidden to exist in both MatchLabelKeys and LabelSelector. MatchLabelKeys cannot be set when LabelSelector isn't set. Keys that don't exist in the incoming pod labels will be ignored. A null or empty list means only match against labelSelector.

This is a beta field and requires the MatchLabelKeysInPodTopologySpread feature gate to be enabled (enabled by default).≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

Ü
maxSkew˙int32"‰MaxSkew describes the degree to which pods may be unevenly distributed. When `whenUnsatisfiable=DoNotSchedule`, it is the maximum permitted difference between the number of matching pods in the target topology and the global minimum. The global minimum is the minimum number of matching pods in an eligible domain or zero if the number of eligible domains is less than MinDomains. For example, in a 3-zone cluster, MaxSkew is set to 1, and pods with the same labelSelector spread as 2/2/1: In this case, the global minimum is 1. | zone1 | zone2 | zone3 | |  P P  |  P P  |   P   | - if MaxSkew is 1, incoming pod can only be scheduled to zone3 to become 2/2/2; scheduling it onto zone1(zone2) would make the ActualSkew(3-1) on zone1(zone2) violate MaxSkew(1). - if MaxSkew is 2, incoming pod can be scheduled onto any zone. When `whenUnsatisfiable=ScheduleAnyway`, it is used to give higher precedence to topologies that satisfy it. It's a required field. Default value is 1 and 0 is not allowed.≤	
integer
µ	

minDomains¶	int32"ê	MinDomains indicates a minimum number of eligible domains. When the number of eligible domains with matching topology keys is less than minDomains, Pod Topology Spread treats "global minimum" as 0, and then the calculation of Skew is performed. And when the number of eligible domains with matching topology keys equals or greater than minDomains, this value has no effect on scheduling. As a result, when the number of eligible domains is less than minDomains, scheduler won't schedule more than maxSkew Pods to those domains. If value is nil, the constraint behaves as if MinDomains is equal to 1. Valid values are integers greater than 0. When value is not nil, WhenUnsatisfiable must be DoNotSchedule.

For example, in a 3-zone cluster, MaxSkew is set to 2, MinDomains is set to 5 and pods with the same labelSelector spread as 2/2/2: | zone1 | zone2 | zone3 | |  P P  |  P P  |  P P  | The number of domains is less than 5(MinDomains), so "global minimum" is treated as 0. In this situation, new pod with the same labelSelector cannot be scheduled, because computed skew will be 3(3 - 0) if new Pod is scheduled to any of the three zones, it will violate MaxSkew.≤	
integer
®
nodeAffinityPolicyë"ÉNodeAffinityPolicy indicates how we will treat Pod's nodeAffinity/nodeSelector when calculating pod topology spread skew. Options are: - Honor: only nodes matching nodeAffinity/nodeSelector are included in the calculations. - Ignore: nodeAffinity/nodeSelector are ignored. All nodes are included in the calculations.

If this value is nil, the behavior is equivalent to the Honor policy.≤
string
â
nodeTaintsPolicyÙ"ÊNodeTaintsPolicy indicates how we will treat node taints when calculating pod topology spread skew. Options are: - Honor: nodes without taints, along with tainted nodes for which the incoming pod has a toleration, are included. - Ignore: node taints are ignored. All nodes are included.

If this value is nil, the behavior is equivalent to the Ignore policy.≤
string
ñ
topologyKeyÜ"¯TopologyKey is the key of node labels. Nodes that have a label with this key and identical values are considered to be in the same topology. We consider each <key, value> as a "bucket", and try to put balanced number of pods into each bucket. We define a domain as a particular instance of a topology. Also, we define an eligible domain as a domain whose nodes meet the requirements of nodeAffinityPolicy and nodeTaintsPolicy. e.g. If TopologyKey is "kubernetes.io/hostname", each Node is a domain of that topology. And, if TopologyKey is "topology.kubernetes.io/zone", each zone is a domain of that topology. It's a required field.≤
string
–
whenUnsatisfiable∫"¨WhenUnsatisfiable indicates how to deal with a pod if it doesn't satisfy the spread constraint. - DoNotSchedule (default) tells the scheduler not to schedule it. - ScheduleAnyway tells the scheduler to schedule the pod in any location,
  but giving higher precedence to topologies that would help reduce the
  skew.
A constraint is considered "Unsatisfiable" for an incoming pod if and only if every possible node assignment for that pod would violate "MaxSkew" on some topology. For example, in a 3-zone cluster, MaxSkew is set to 1, and pods with the same labelSelector spread as 3/1/1: | zone1 | zone2 | zone3 | | P P P |   P   |   P   | If WhenUnsatisfiable is set to DoNotSchedule, incoming pod can only be scheduled to zone2(zone3) to become 3/2/1(3/1/2) as ActualSkew(2-1) on zone2(zone3) satisfies MaxSkew(1). In other words, the cluster can still be imbalanced, but scheduler won't make it *more* imbalanced. It's a required field.≤
string
ÿ
,io.k8s.api.core.v1.TypedLocalObjectReferenceß"~TypedLocalObjectReference contains enough information to let you locate the typed referenced object inside the same namespace.ökindöname≤
object Â
⁄
apiGroupÕ"øAPIGroup is the group for the resource being referenced. If APIGroup is not specified, the specified Kind must be in the core API group. For any other third-party types, APIGroup is required.≤
string
B
kind:"-Kind is the type of resource being referenced≤
string
B
name:"-Name is the name of resource being referenced≤
string˙"
x-kubernetes-map-type	atomic

´
'io.k8s.api.core.v1.TypedObjectReferenceˇ"^TypedObjectReference contains enough information to let you locate the typed referenced objectökindöname≤
object Ç
⁄
apiGroupÕ"øAPIGroup is the group for the resource being referenced. If APIGroup is not specified, the specified Kind must be in the core API group. For any other third-party types, APIGroup is required.≤
string
B
kind:"-Kind is the type of resource being referenced≤
string
B
name:"-Name is the name of resource being referenced≤
string
ö
	namespaceå"˛Namespace is the namespace of resource being referenced Note that when a namespace is specified, a gateway.networking.k8s.io/ReferenceGrant object is required in the referent namespace to allow that namespace's owner to accept the reference. See the ReferenceGrant documentation for details. (Alpha) This field requires the CrossNamespaceVolumeDataSource feature gate to be enabled.≤
string
¯R
io.k8s.api.core.v1.Volume⁄R"[Volume represents a named volume in a pod that may be accessed by any container in the pod.öname≤
object ÁQ
Ã
awsElasticBlockStore≥
A#/definitions/io.k8s.api.core.v1.AWSElasticBlockStoreVolumeSource"ÌawsElasticBlockStore represents an AWS Disk resource that is attached to a kubelet's host machine and then exposed to the pod. Deprecated: AWSElasticBlockStore is deprecated. All operations for the in-tree awsElasticBlockStore type are redirected to the ebs.csi.aws.com CSI driver. More info: https://kubernetes.io/docs/concepts/storage/volumes#awselasticblockstore
•
	azureDiskó
6#/definitions/io.k8s.api.core.v1.AzureDiskVolumeSource"‹azureDisk represents an Azure Data Disk mount on the host and bind mount to the pod. Deprecated: AzureDisk is deprecated. All operations for the in-tree azureDisk type are redirected to the disk.csi.azure.com CSI driver.
®
	azureFileö
6#/definitions/io.k8s.api.core.v1.AzureFileVolumeSource"ﬂazureFile represents an Azure File Service mount on the host and bind mount to the pod. Deprecated: AzureFile is deprecated. All operations for the in-tree azureFile type are redirected to the file.csi.azure.com CSI driver.
„
cephfsÿ
3#/definitions/io.k8s.api.core.v1.CephFSVolumeSource"†cephFS represents a Ceph FS mount on the host that shares a pod's lifetime. Deprecated: CephFS is deprecated and the in-tree cephfs type is no longer supported.
ÿ
cinderÕ
3#/definitions/io.k8s.api.core.v1.CinderVolumeSource"ïcinder represents a cinder volume attached and mounted on kubelets host machine. Deprecated: Cinder is deprecated. All operations for the in-tree cinder type are redirected to the cinder.csi.openstack.org CSI driver. More info: https://examples.k8s.io/mysql-cinder-pd/README.md
à
	configMap{
6#/definitions/io.k8s.api.core.v1.ConfigMapVolumeSource"AconfigMap represents a configMap that should populate this volume
´
csi£
0#/definitions/io.k8s.api.core.v1.CSIVolumeSource"ocsi (Container Storage Interface) represents ephemeral storage that is handled by certain external CSI drivers.
û
downwardAPIé
8#/definitions/io.k8s.api.core.v1.DownwardAPIVolumeSource"RdownwardAPI represents downward API about the pod that should populate this volume
÷
emptyDir…
5#/definitions/io.k8s.api.core.v1.EmptyDirVolumeSource"èemptyDir represents a temporary directory that shares a pod's lifetime. More info: https://kubernetes.io/docs/concepts/storage/volumes#emptydir
◊
	ephemeral…
6#/definitions/io.k8s.api.core.v1.EphemeralVolumeSource"éephemeral represents a volume that is handled by a cluster storage driver. The volume's lifecycle is tied to the pod that defines it - it will be created before the pod starts, and deleted when the pod is removed.

Use this if: a) the volume is only needed while the pod runs, b) features of normal volumes like restoring from snapshot or capacity
   tracking are needed,
c) the storage driver is specified through a storage class, and d) the storage driver supports dynamic volume provisioning through
   a PersistentVolumeClaim (see EphemeralVolumeSource for more
   information on the connection between this volume type
   and PersistentVolumeClaim).

Use PersistentVolumeClaim or one of the vendor-specific APIs for volumes that persist for longer than the lifecycle of an individual pod.

Use CSI for light-weight local ephemeral volumes if the CSI driver is meant to be used that way - see the documentation of the driver for more information.

A pod can use both types of ephemeral volumes and persistent volumes at the same time.
™
fc£
/#/definitions/io.k8s.api.core.v1.FCVolumeSource"pfc represents a Fibre Channel resource that is attached to a kubelet's host machine and then exposed to the pod.
˜

flexVolumeË
1#/definitions/io.k8s.api.core.v1.FlexVolumeSource"≤flexVolume represents a generic volume resource that is provisioned/attached using an exec based plugin. Deprecated: FlexVolume is deprecated. Consider using a CSIDriver instead.
†
flockerî
4#/definitions/io.k8s.api.core.v1.FlockerVolumeSource"€flocker represents a Flocker volume attached to a kubelet's host machine. This depends on the Flocker control service being running. Deprecated: Flocker is deprecated and the in-tree flocker type is no longer supported.
ø
gcePersistentDisk©
>#/definitions/io.k8s.api.core.v1.GCEPersistentDiskVolumeSource"ÊgcePersistentDisk represents a GCE Disk resource that is attached to a kubelet's host machine and then exposed to the pod. Deprecated: GCEPersistentDisk is deprecated. All operations for the in-tree gcePersistentDisk type are redirected to the pd.csi.storage.gke.io CSI driver. More info: https://kubernetes.io/docs/concepts/storage/volumes#gcepersistentdisk
…
gitRepoΩ
4#/definitions/io.k8s.api.core.v1.GitRepoVolumeSource"ÑgitRepo represents a git repository at a particular revision. Deprecated: GitRepo is deprecated. To provision a container with a git repo, mount an EmptyDir into an InitContainer that clones the repo using git, then mount the EmptyDir into the Pod's container.
Ù
	glusterfsÊ
6#/definitions/io.k8s.api.core.v1.GlusterfsVolumeSource"´glusterfs represents a Glusterfs mount on the host that shares a pod's lifetime. Deprecated: Glusterfs is deprecated and the in-tree glusterfs type is no longer supported.
î
hostPathá
5#/definitions/io.k8s.api.core.v1.HostPathVolumeSource"ÕhostPath represents a pre-existing file or directory on the host machine that is directly exposed to the container. This is generally used for system agents or other privileged things that are allowed to see the host machine. Most containers will NOT need this. More info: https://kubernetes.io/docs/concepts/storage/volumes#hostpath
á
image˝
2#/definitions/io.k8s.api.core.v1.ImageVolumeSource"∆image represents an OCI object (a container image or artifact) pulled and mounted on the kubelet's host machine. The volume is resolved at pod startup depending on which PullPolicy value is provided:

- Always: the kubelet always attempts to pull the reference. Container creation will fail If the pull fails. - Never: the kubelet never pulls the reference and only uses a local image or artifact. Container creation will fail if the reference isn't present. - IfNotPresent: the kubelet pulls if the reference isn't already present on disk. Container creation will fail if the reference isn't present and the pull fails.

The volume gets re-resolved if the pod gets deleted and recreated, which means that new remote content will become available on pod recreation. A failure to resolve or pull the image during pod startup will block containers from starting and may add significant latency. Failures will be retried using normal volume backoff and will be reported on the pod reason and message. The types of objects that may be mounted by this volume are defined by the container runtime implementation on a host machine and at minimum must include all valid types supported by the container image field. The OCI object gets mounted in a single directory (spec.containers[*].volumeMounts.mountPath) by merging the manifest layers in the same way as for container images. The volume will be mounted read-only (ro). Sub path mounts for containers are not supported (spec.containers[*].volumeMounts.subpath) before 1.33. The field spec.securityContext.fsGroupChangePolicy has no effect on this volume type.
¯
iscsiÓ
2#/definitions/io.k8s.api.core.v1.ISCSIVolumeSource"∑iscsi represents an ISCSI Disk resource that is attached to a kubelet's host machine and then exposed to the pod. More info: https://kubernetes.io/docs/concepts/storage/volumes/#iscsi
≥
name™"úname of the volume. Must be a DNS_LABEL and unique within the pod. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names/#names≤
string
ƒ
nfsº
0#/definitions/io.k8s.api.core.v1.NFSVolumeSource"ánfs represents an NFS mount on the host that shares a pod's lifetime More info: https://kubernetes.io/docs/concepts/storage/volumes#nfs
¨
persistentVolumeClaimí
B#/definitions/io.k8s.api.core.v1.PersistentVolumeClaimVolumeSource"ÀpersistentVolumeClaimVolumeSource represents a reference to a PersistentVolumeClaim in the same namespace. More info: https://kubernetes.io/docs/concepts/storage/persistent-volumes#persistentvolumeclaims
¡
photonPersistentDisk®
A#/definitions/io.k8s.api.core.v1.PhotonPersistentDiskVolumeSource"‚photonPersistentDisk represents a PhotonController persistent disk attached and mounted on kubelets host machine. Deprecated: PhotonPersistentDisk is deprecated and the in-tree photonPersistentDisk type is no longer supported.
∑
portworxVolume§
5#/definitions/io.k8s.api.core.v1.PortworxVolumeSource"ÍportworxVolume represents a portworx volume attached and mounted on kubelets host machine. Deprecated: PortworxVolume is deprecated. All operations for the in-tree portworxVolume type are redirected to the pxd.portworx.com CSI driver.
ñ
	projectedà
6#/definitions/io.k8s.api.core.v1.ProjectedVolumeSource"Nprojected items for all in one resources secrets, configmaps, and downward API
Ë
quobyte‹
4#/definitions/io.k8s.api.core.v1.QuobyteVolumeSource"£quobyte represents a Quobyte mount on the host that shares a pod's lifetime. Deprecated: Quobyte is deprecated and the in-tree quobyte type is no longer supported.
ﬂ
rbd◊
0#/definitions/io.k8s.api.core.v1.RBDVolumeSource"¢rbd represents a Rados Block Device mount on the host that shares a pod's lifetime. Deprecated: RBD is deprecated and the in-tree rbd type is no longer supported.
Ù
scaleIOË
4#/definitions/io.k8s.api.core.v1.ScaleIOVolumeSource"ØscaleIO represents a ScaleIO persistent volume attached and mounted on Kubernetes nodes. Deprecated: ScaleIO is deprecated and the in-tree scaleIO type is no longer supported.
≈
secret∫
3#/definitions/io.k8s.api.core.v1.SecretVolumeSource"Çsecret represents a secret that should populate this volume. More info: https://kubernetes.io/docs/concepts/storage/volumes#secret
ı
	storageosÁ
6#/definitions/io.k8s.api.core.v1.StorageOSVolumeSource"¨storageOS represents a StorageOS volume attached and mounted on Kubernetes nodes. Deprecated: StorageOS is deprecated and the in-tree storageos type is no longer supported.
¬
vsphereVolume∞
?#/definitions/io.k8s.api.core.v1.VsphereVirtualDiskVolumeSource"ÏvsphereVolume represents a vSphere volume attached and mounted on kubelets host machine. Deprecated: VsphereVolume is deprecated. All operations for the in-tree vsphereVolume type are redirected to the csi.vsphere.vmware.com CSI driver.
÷
io.k8s.api.core.v1.VolumeDevice≤"JvolumeDevice describes a mapping of a raw block device within a container.önameö
devicePath≤
object √
l

devicePath^"QdevicePath is the path inside of the container that the device will be mapped to.≤
string
S
nameK">name must match the name of a persistentVolumeClaim in the pod≤
string
Ó
(io.k8s.api.core.v1.VolumeHealthCondition¡"SVolumeHealthCondition represents an adverse health condition reported for a volume.östatusöreason≤
object À
u
messagej"]message is a human-readable description. Maximum permitted length of a message is 1024 bytes.≤
string
…
reasonæ"∞reason is a brief CamelCase machine-parseable reason. Together with status it forms the unique identity of a condition entry. Maximum permitted length of a reason is 256 bytes.≤
string
Ö
status˙"Ïstatus is the machine-parseable health category. Possible values: - "Inaccessible": the volume cannot be accessed. - "DataLoss": data loss has been detected on the volume. - "Degraded": the volume is functioning with reduced capability.≤
string
Ì
%io.k8s.api.core.v1.VolumeHealthStatus√"bVolumeHealthStatus contains health information for a volume reported by the CSI controller plugin.≤
object –
∞
healthConditionsõ"£conditions is the set of adverse conditions reported by the CSI controller plugin. An empty list means no adverse condition. At most 16 conditions may be reported.≤
array∫:
8
6#/definitions/io.k8s.api.core.v1.VolumeHealthCondition˙2
x-kubernetes-list-map-keys- status
- reason
˙ 
x-kubernetes-list-typemap
˙)
x-kubernetes-patch-merge-key	status
˙'
x-kubernetes-patch-strategymerge

ö
lastTransitionTimeÉ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"HlastTransitionTime is when the current set of conditions first appeared.
¬
io.k8s.api.core.v1.VolumeMountü"@VolumeMount describes a mounting of a Volume within a container.önameö	mountPath≤
object ª
¿
bindMountOptions´"ÎbindMountOptions is the list of additional bind mount options to apply when mounting this volume into the container. Allowed values are noexec, nodev, and nosuid. These are Linux mount options and have no effect on Windows nodes. This field is not supported with image volumes. This is an alpha field and requires enabling the VolumeBindMountOptions feature gate.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset

Z
	mountPathM"@Path within the container at which the volume should be mounted.≤
string
◊
mountPropagation¬"¥mountPropagation determines how mounts are propagated from the host to container and the other way around. When not set, MountPropagationNone is used. This field is beta in 1.10. When RecursiveReadOnly is set to IfPossible or to Enabled, MountPropagation must be None or unspecified (which defaults to None).≤
string
:
name2"%This must match the Name of a Volume.≤
string
t
readOnlyh"ZMounted read-only if true, read-write otherwise (false or unspecified). Defaults to false.≤	
boolean
≈
recursiveReadOnlyØ"°RecursiveReadOnly specifies whether read-only mounts should be handled recursively.

If ReadOnly is false, this field has no meaning and must be unspecified.

If ReadOnly is true, and this field is set to Disabled, the mount is not made recursively read-only.  If this field is set to IfPossible, the mount is made recursively read-only, if it is supported by the container runtime.  If this field is set to Enabled, the mount is made recursively read-only if it is supported by the container runtime, otherwise the pod will not be started and an error will be generated to indicate the reason.

If this field is set to IfPossible or Enabled, MountPropagation must be set to None (or be unspecified, which defaults to None).

If this field is not specified, it is treated as an equivalent of Disabled.≤
string
É
subPathx"kPath within the volume from which the container's volume should be mounted. Defaults to "" (volume's root).≤
string
ø
subPathExprØ"°Expanded path within the volume from which the container's volume should be mounted. Behaves similarly to SubPath but environment variable references $(VAR_NAME) are expanded using the container's environment. Defaults to "" (volume's root). SubPathExpr and SubPath are mutually exclusive.≤
string
˜
$io.k8s.api.core.v1.VolumeMountStatusŒ"0VolumeMountStatus shows status of volume mounts.önameö	mountPath≤
object ˙
L
	mountPath?"2MountPath corresponds to the original VolumeMount.≤
string
N
nameF"9Name corresponds to the name of the original VolumeMount.≤
string
K
readOnly?"1ReadOnly corresponds to the original VolumeMount.≤	
boolean
˚
recursiveReadOnlyÂ"◊RecursiveReadOnly must be set to Disabled, Enabled, or unspecified (for non-readonly mounts). An IfPossible value in the original VolumeMount must be translated to Disabled or Enabled, depending on the mount result.≤
string
é
volumeStatus~
-#/definitions/io.k8s.api.core.v1.VolumeStatus"MvolumeStatus represents volume-type-specific status about the mounted volume.
ë
%io.k8s.api.core.v1.VolumeNodeAffinityÁ"^VolumeNodeAffinity defines constraints that limit what nodes this volume can be accessed from.≤
object y
w
requiredk
-#/definitions/io.k8s.api.core.v1.NodeSelector":required specifies hard node constraints that must be met.
ä
#io.k8s.api.core.v1.VolumeProjection‚"rProjection that may be projected along with other supported volume types. Exactly one of these fields must be set.≤
object ﬂ
 
clusterTrustBundle≥
=#/definitions/io.k8s.api.core.v1.ClusterTrustBundleProjection"ÒClusterTrustBundle allows a pod to access the `.spec.trustBundle` field of ClusterTrustBundle objects in an auto-updating file.

Alpha, gated by the ClusterTrustBundleProjection feature gate.

ClusterTrustBundle objects can either be selected by name, or by the combination of signer name and a label selector.

Kubelet performs aggressive normalization of the PEM contents written into the pod filesystem.  Esoteric PEM features such as inter-block comments and block headers are stripped.  Certificates are deduplicated. The ordering of certificates within the file is arbitrary, and Kubelet may change the order over time.
~
	configMapq
4#/definitions/io.k8s.api.core.v1.ConfigMapProjection"9configMap information about the configMap data to project
Ü
downwardAPIw
6#/definitions/io.k8s.api.core.v1.DownwardAPIProjection"=downwardAPI information about the downwardAPI data to project
Â
podCertificate“
9#/definitions/io.k8s.api.core.v1.PodCertificateProjection"îProjects an auto-rotating credential bundle (private key and certificate chain) that the pod can use either as a TLS client or server.

Kubelet generates a private key and uses it to send a PodCertificateRequest to the named signer.  Once the signer approves the request and issues a certificate chain, Kubelet writes the key and certificate chain to the pod filesystem.  The pod does not start until certificates have been issued for each podCertificate projected volume source in its spec.

Kubelet will begin trying to rotate the certificate at the time indicated by the signer using the PodCertificateRequest.Status.BeginRefreshAt timestamp.

Kubelet can write a single file, indicated by the credentialBundlePath field, or separate files, indicated by the keyPath and certificateChainPath fields.

The credential bundle is a single file in PEM format.  The first PEM entry is the private key (in PKCS#8 format), and the remaining PEM entries are the certificate chain issued by the signer (typically, signers will return their certificate chain in leaf-to-root order).

Prefer using the credential bundle format, since your application code can read it atomically.  If you use keyPath and certificateChainPath, your application must make two separate file reads. If these coincide with a certificate rotation, it is possible that the private key and leaf certificate you read may not correspond to each other.  Your application will need to check for this condition, and re-read until they are consistent.

The named signer controls chooses the format of the certificate it issues; consult the signer implementation's documentation to learn how to use the certificates it issues.
r
secreth
1#/definitions/io.k8s.api.core.v1.SecretProjection"3secret information about the secret data to project
™
serviceAccountTokení
>#/definitions/io.k8s.api.core.v1.ServiceAccountTokenProjection"PserviceAccountToken is information about the serviceAccountToken data to project
∫
-io.k8s.api.core.v1.VolumeResourceRequirementsà"TVolumeResourceRequirements describes the storage resource requirements for a volume.≤
object £
ˆ
limitsÎ"õLimits describes the maximum amount of compute resources allowed. More info: https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
ß
requestsö" Requests describes the minimum amount of compute resources required. If Requests is omitted for a container, it defaults to Limits if that is explicitly specified, otherwise to an implementation-defined value. Requests cannot exceed Limits. More info: https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/™?
=
;#/definitions/io.k8s.apimachinery.pkg.api.resource.Quantity≤
object
Õ
io.k8s.api.core.v1.VolumeStatus©"eVolumeStatus represents the status of a mounted volume. At most one of its members must be specified.≤
object ≥
∞
image¶
2#/definitions/io.k8s.api.core.v1.ImageVolumeStatus"pimage represents an OCI object (a container image or artifact) pulled and mounted on the kubelet's host machine.
†
1io.k8s.api.core.v1.VsphereVirtualDiskVolumeSourceÍ"%Represents a vSphere volume resource.ö
volumePath≤
object ß
 
fsTypeø"±fsType is filesystem type to mount. Must be a filesystem type supported by the host operating system. Ex. "ext4", "xfs", "ntfs". Implicitly inferred to be "ext4" if unspecified.≤
string
è
storagePolicyID|"ostoragePolicyID is the storage Policy Based Management (SPBM) profile ID associated with the StoragePolicyName.≤
string
o
storagePolicyNameZ"MstoragePolicyName is the storage Policy Based Management (SPBM) profile name.≤
string
U

volumePathG":volumePath is the path that identifies vSphere volume vmdk≤
string
⁄
*io.k8s.api.core.v1.WeightedPodAffinityTerm´"vThe weights of all of the matched WeightedPodAffinityTerm fields are added per-node to find the most preferred node(s)öweightöpodAffinityTerm≤
object â
è
podAffinityTerm|
0#/definitions/io.k8s.api.core.v1.PodAffinityTerm"HRequired. A pod affinity term, associated with the corresponding weight.
u
weightkint32"Vweight associated with matching the corresponding podAffinityTerm, in the range 1-100.≤	
integer
ö	
0io.k8s.api.core.v1.WindowsSecurityContextOptionsÂ"OWindowsSecurityContextOptions contain Windows-specific options and credentials.≤
object Ö
È
gmsaCredentialSpec“"ƒGMSACredentialSpec is where the GMSA admission webhook (https://github.com/kubernetes-sigs/windows-gmsa) inlines the contents of the GMSA credential spec named by the GMSACredentialSpecName field.≤
string
m
gmsaCredentialSpecNameS"FGMSACredentialSpecName is the name of the GMSA credential spec to use.≤
string
Â
hostProcess’"∆HostProcess determines if a container should be run as a 'Host Process' container. All of a Pod's containers must have the same effective HostProcess value (it is not allowed to have a mix of HostProcess containers and non-HostProcess containers). In addition, if HostProcess is true then HostNetwork must also be set to true.≤	
boolean
ø
runAsUserName≠"üThe UserName in Windows to run the entrypoint of the container process. Defaults to the user specified in image metadata if unspecified. May also be set in PodSecurityContext. If set in both SecurityContext and PodSecurityContext, the value specified in SecurityContext takes precedence.≤
string
–
 io.k8s.api.discovery.v1.Endpoint´"FEndpoint represents a single logical "backend" implementing a service.ö	addresses≤
object »
ñ
	addressesà"»addresses of this endpoint. For EndpointSlices of addressType "IPv4" or "IPv6", the values are IP addresses in canonical form. The syntax and semantics of other addressType values are not defined. This must contain at least one address but no more than 100. EndpointSlices generated by the EndpointSlice controller will always have exactly 1 address. No semantics are defined for additional addresses beyond the first, and kube-proxy does not look at them.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset

î

conditionsÖ
8#/definitions/io.k8s.api.discovery.v1.EndpointConditions"Iconditions contains information about the current status of the endpoint.
æ
deprecatedTopologyß"âdeprecatedTopology contains topology information part of the v1beta1 API. This field is deprecated, and will be removed when the v1beta1 API is removed (no sooner than kubernetes v1.24).  While this field can hold values, it is not writable through the v1 API, and any attempts to write to it will be silently ignored. Topology information can be found in the zone and nodeName fields instead.™
≤
string≤
object
è
hintsÖ
3#/definitions/io.k8s.api.discovery.v1.EndpointHints"Nhints contains information associated with how an endpoint should be consumed.
Œ
hostname¡"≥hostname of this endpoint. This field may be used by consumers of endpoints to distinguish endpoints from each other (e.g. in DNS names). Multiple endpoints which use the same hostname should be considered fungible (e.g. multiple A values in DNS). Must be lowercase and pass DNS Label (RFC 1123) validation.≤
string
í
nodeNameÖ"xnodeName represents the name of the Node hosting this endpoint. This can be used to determine endpoints local to a Node.≤
string
ê
	targetRefÇ
0#/definitions/io.k8s.api.core.v1.ObjectReference"NtargetRef is a reference to a Kubernetes object that represents this endpoint.
J
zoneB"5zone is the name of the Zone this endpoint exists in.≤
string
ﬁ
*io.k8s.api.discovery.v1.EndpointConditionsØ"CEndpointConditions represents the current condition of an endpoint.≤
object €
ç
readyÉ"Ùready indicates that this endpoint is ready to receive traffic, according to whatever system is managing the endpoint. A nil value should be interpreted as "true". In general, an endpoint should be marked ready if it is serving and not terminating, though this can be overridden in some cases, such as when the associated Service has set the publishNotReadyAddresses flag.≤	
boolean
¬
serving∂"ßserving indicates that this endpoint is able to receive traffic, according to whatever system is managing the endpoint. For endpoints backed by pods, the EndpointSlice controller will mark the endpoint as serving if the pod's Ready condition is True. A nil value should be interpreted as "true".≤	
boolean
É
terminatingt"fterminating indicates that this endpoint is terminating. A nil value should be interpreted as "false".≤	
boolean
Ü
%io.k8s.api.discovery.v1.EndpointHints‹"KEndpointHints provides hints describing how an endpoint should be consumed.≤
object Ä
˝
forNodes"âforNodes indicates the node(s) this endpoint should be consumed by when using topology aware routing. May contain a maximum of 8 entries.≤
array∫1
/
-#/definitions/io.k8s.api.discovery.v1.ForNode˙#
x-kubernetes-list-type	atomic

˝
forZones"âforZones indicates the zone(s) this endpoint should be consumed by when using topology aware routing. May contain a maximum of 8 entries.≤
array∫1
/
-#/definitions/io.k8s.api.discovery.v1.ForZone˙#
x-kubernetes-list-type	atomic

Í
$io.k8s.api.discovery.v1.EndpointPort¡"7EndpointPort represents a Port used by an EndpointSlice≤
object ‘
â
appProtocol˘"ÎThe application protocol for this port. This is used as a hint for implementations to offer richer behavior for protocols that they understand. This field follows standard Kubernetes label syntax. Valid values are either:

* Un-prefixed protocol names - reserved for IANA standard service names (as per RFC-6335 and https://www.iana.org/assignments/service-names).

* Kubernetes-defined prefixed names:
  * 'kubernetes.io/h2c' - HTTP/2 prior knowledge over cleartext as described in https://www.rfc-editor.org/rfc/rfc9113.html#name-starting-http-2-with-prior-
  * 'kubernetes.io/ws'  - WebSocket over cleartext as described in https://www.rfc-editor.org/rfc/rfc6455
  * 'kubernetes.io/wss' - WebSocket over TLS as described in https://www.rfc-editor.org/rfc/rfc6455

* Other protocols should use implementation-defined prefixed names such as mycompany.com/my-custom-protocol.≤
string
’
nameÃ"æname represents the name of this port. All ports in an EndpointSlice must have a unique name. If the EndpointSlice is derived from a Kubernetes service, this corresponds to the Service.ports[].name. Name must either be an empty string or pass DNS_LABEL validation: * must be no more than 63 characters long. * must consist of lower case alphanumeric characters or '-'. * must start and end with an alphanumeric character. Default is empty string.≤
string
ı
portÏint32"÷port represents the port number of the endpoint. If the EndpointSlice is derived from a Kubernetes service, this must be set to the service's target port. EndpointSlices used for other purposes may have a nil port.≤	
integer
v
protocolj"]protocol represents the IP protocol for this port. Must be UDP, TCP, or SCTP. Default is TCP.≤
string˙"
x-kubernetes-map-type	atomic

⁄
%io.k8s.api.discovery.v1.EndpointSlice∞"–EndpointSlice represents a set of service endpoints. Most EndpointSlices are created by the EndpointSlice controller to represent the Pods selected by Service objects. For a given service there may be multiple EndpointSlice objects which must be joined to produce the full set of endpoints; you can find all of the slices for a given service by listing EndpointSlices in the service's namespace whose `kubernetes.io/service-name` label contains the service's name.öaddressType≤
object ⁄
†
addressTypeê"ÇaddressType specifies the type of address carried by this EndpointSlice. All addresses in this slice must be the same type. This field is immutable after creation. The following address types are currently supported: * IPv4: Represents an IPv4 Address. * IPv6: Represents an IPv6 Address. * FQDN: Represents a Fully Qualified Domain Name. (Deprecated) The EndpointSlice controller only generates, and kube-proxy only processes, slices of addressType "IPv4" and "IPv6". No semantics are defined for the "FQDN" type.≤
string
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
ﬂ
	endpoints—"jendpoints is a list of unique endpoints in this slice. Each slice may include a maximum of 1000 endpoints.≤
array∫2
0
.#/definitions/io.k8s.api.discovery.v1.Endpoint˙#
x-kubernetes-list-type	atomic

π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
h
metadata\
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"Standard object's metadata.
Î
ports·"ıports specifies the list of network ports exposed by each endpoint in this slice. Each port must have a unique name. Each slice may include a maximum of 100 ports. Services always have at least 1 port, so EndpointSlices generated by the EndpointSlice controller will likewise always have at least 1 port. EndpointSlices used for other purposes may have an empty ports list.≤
array∫6
4
2#/definitions/io.k8s.api.discovery.v1.EndpointPort˙#
x-kubernetes-list-type	atomic
˙c
x-kubernetes-group-version-kind@>- group: discovery.k8s.io
  kind: EndpointSlice
  version: v1

Ω
)io.k8s.api.discovery.v1.EndpointSliceListè"6EndpointSliceList represents a list of endpoint slicesöitems≤
object ÷
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
s
itemsj"$items is the list of endpoint slices≤
array∫7
5
3#/definitions/io.k8s.api.discovery.v1.EndpointSlice
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
b
metadataV
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"Standard list metadata.˙g
x-kubernetes-group-version-kindDB- group: discovery.k8s.io
  kind: EndpointSliceList
  version: v1

√
io.k8s.api.discovery.v1.ForNodeü"LForNode provides information about which nodes should consume this endpoint.öname≤
object <
:
name2"%name represents the name of the node.≤
string
√
io.k8s.api.discovery.v1.ForZoneü"LForZone provides information about which zones should consume this endpoint.öname≤
object <
:
name2"%name represents the name of the zone.≤
string
°
(io.k8s.api.networking.v1.HTTPIngressPathÙ"oHTTPIngressPath associates a path with a backend. Incoming urls matching the path are forwarded to the backend.öpathTypeöbackend≤
object ﬂ

ü
backendì
5#/definitions/io.k8s.api.networking.v1.IngressBackend"Zbackend defines the referenced service endpoint to which the traffic will be forwarded to.
•
pathú"épath is matched against the path of an incoming request. Currently it can contain characters disallowed from the conventional "path" part of a URL as defined by RFC 3986. Paths must begin with a '/' and must be present when using PathType with value "Exact" or "Prefix".≤
string
í
pathTypeÖ"˜pathType determines the interpretation of the path matching. PathType can be one of the following values: * Exact: Matches the URL path exactly. * Prefix: Matches based on a URL path prefix split by '/'. Matching is
  done on a path element by element basis. A path element refers is the
  list of labels in the path split by the '/' separator. A request is a
  match for path p if every p is an element-wise prefix of p of the
  request path. Note that if the last element of the path is a substring
  of the last element in request path, it is not a match (e.g. /foo/bar
  matches /foo/bar/baz, but does not match /foo/barbaz).
* ImplementationSpecific: Interpretation of the Path matching is up to
  the IngressClass. Implementations can treat this as a separate PathType
  or treat it identically to Prefix or Exact path types.
Implementations are required to support all path types.≤
string
®
-io.k8s.api.networking.v1.HTTPIngressRuleValueˆ"£HTTPIngressRuleValue is a list of http selectors pointing to backends. In the example: http://<host>/<path>?<searchpart> -> backend where where parts of the url correspond to RFC 3986, this resource will be used to match against everything after the last '/' and before the first '?' or '#'.öpaths≤
object π
∂
paths¨"=paths is a collection of paths that map requests to backends.≤
array∫:
8
6#/definitions/io.k8s.api.networking.v1.HTTPIngressPath˙#
x-kubernetes-list-type	atomic

¥
 io.k8s.api.networking.v1.Ingressè"ÄIngress is a collection of rules that allow inbound connections to reach the endpoints defined by a backend. An Ingress can be configured to give services externally-reachable urls, load balance traffic, terminate SSL, offer name based virtual hosting etc.≤
object ú

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
‡
metadata”
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ëmetadata is the standard object metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ÿ
specœ
2#/definitions/io.k8s.api.networking.v1.IngressSpec"òspec is the desired state of the Ingress. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status
ﬁ
status”
4#/definitions/io.k8s.api.networking.v1.IngressStatus"östatus is the current state of the Ingress. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙^
x-kubernetes-group-version-kind;9- group: networking.k8s.io
  kind: Ingress
  version: v1

‰
'io.k8s.api.networking.v1.IngressBackend∏"DIngressBackend describes all endpoints for a given service and port.≤
object „
±
resource§
:#/definitions/io.k8s.api.core.v1.TypedLocalObjectReference"Âresource is an ObjectRef to another Kubernetes resource in the namespace of the Ingress object. If resource is specified, a service.Name and service.Port must not be specified. This is a mutually exclusive setting with "Service".
¨
service†
<#/definitions/io.k8s.api.networking.v1.IngressServiceBackend"`service references a service as a backend. This is a mutually exclusive setting with "Resource".
⁄
%io.k8s.api.networking.v1.IngressClass∞"ÛIngressClass represents the class of the Ingress, referenced by the Ingress Spec. The `ingressclass.kubernetes.io/is-default-class` annotation can be used to indicate that an IngressClass should be considered default. When a single IngressClass resource has this annotation set to true, new Ingress resources without a class specified will be assigned this default class.≤
object ≈
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
‡
metadata”
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ëmetadata is the standard object metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
‚
specŸ
7#/definitions/io.k8s.api.networking.v1.IngressClassSpec"ùspec is the desired state of the IngressClass. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status˙c
x-kubernetes-group-version-kind@>- group: networking.k8s.io
  kind: IngressClass
  version: v1

∫
)io.k8s.api.networking.v1.IngressClassListå"3IngressClassList is a collection of IngressClasses.öitems≤
object ÷
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
s
itemsj"$items is the list of IngressClasses.≤
array∫7
5
3#/definitions/io.k8s.api.networking.v1.IngressClass
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
b
metadataV
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"Standard list metadata.˙g
x-kubernetes-group-version-kindDB- group: networking.k8s.io
  kind: IngressClassList
  version: v1

°
8io.k8s.api.networking.v1.IngressClassParametersReference‰"}IngressClassParametersReference identifies an API object. This can be used to specify a cluster or namespace-scoped resource.ökindöname≤
object »
⁄
apiGroupÕ"øapiGroup is the group for the resource being referenced. If APIGroup is not specified, the specified Kind must be in the core API group. For any other third-party types, APIGroup is required.≤
string
C
kind;".kind is the type of resource being referenced.≤
string
C
name;".name is the name of resource being referenced.≤
string
¬
	namespace¥"¶namespace is the namespace of the resource being referenced. This field is required when scope is set to "Namespace" and must be unset when scope is set to "Cluster".≤
string
ô
scopeè"Åscope represents if this refers to a cluster or namespace scoped resource. This may be set to "Cluster" (default) or "Namespace".≤
string
∞
)io.k8s.api.networking.v1.IngressClassSpecÇ"DIngressClassSpec provides information about the class of an Ingress.≤
object ≠
¶

controlleró"âcontroller refers to the name of the controller that should handle this class. This allows for different "flavors" that are controlled by the same controller. For example, you may have different parameters for the same implementing controller. This should be specified as a domain-prefixed path no more than 250 characters in length, e.g. "acme.io/ingress-controller". This field is immutable.≤
string
Å

parametersÚ
F#/definitions/io.k8s.api.networking.v1.IngressClassParametersReference"ßparameters is a link to a custom resource containing additional configuration for the controller. This is optional if the controller does not require extra parameters.
á	
$io.k8s.api.networking.v1.IngressListﬁ"'IngressList is a collection of Ingress.öitems≤
object π
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
g
items^"items is the list of Ingress.≤
array∫2
0
.#/definitions/io.k8s.api.networking.v1.Ingress
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
–
metadata√
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÉStandard object's metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙b
x-kubernetes-group-version-kind?=- group: networking.k8s.io
  kind: IngressList
  version: v1

í
3io.k8s.api.networking.v1.IngressLoadBalancerIngress⁄"RIngressLoadBalancerIngress represents the status of a load-balancer ingress point.≤
object ˜
]
hostnameQ"Dhostname is set for load-balancer ingress points that are DNS based.≤
string
P
ipJ"=ip is set for load-balancer ingress points that are IP based.≤
string
√
portsπ"Hports provides information about the ports exposed by this LoadBalancer.≤
array∫<
:
8#/definitions/io.k8s.api.networking.v1.IngressPortStatus˙#
x-kubernetes-list-type	atomic

÷
2io.k8s.api.networking.v1.IngressLoadBalancerStatusü"CIngressLoadBalancerStatus represents the status of a load-balancer.≤
object À
»
ingressº"Bingress is a list containing ingress points for the load-balancer.≤
array∫E
C
A#/definitions/io.k8s.api.networking.v1.IngressLoadBalancerIngress˙#
x-kubernetes-list-type	atomic

≤
*io.k8s.api.networking.v1.IngressPortStatusÉ"BIngressPortStatus represents the error condition of a service portöportöprotocol≤
object û
Ÿ
errorœ"¡error is to record the problem with the service port The format of the error shall comply with the following rules: - built-in error values shall be specified in this file and those shall use
  CamelCase names
- cloud provider specific error values must have names that comply with the
  format foo.example.com/CamelCase.≤
string
I
portAint32",port is the port number of the ingress port.≤	
integer
u
protocoli"\protocol is the protocol of the ingress port. The supported values are: "TCP", "UDP", "SCTP"≤
string
ü
$io.k8s.api.networking.v1.IngressRuleˆ"ÏIngressRule represents the rules mapping the paths under a specified host to the related backend services. Incoming requests are first evaluated for a host match, then routed to the backend associated with the matching IngressRuleValue.≤
object ¯
‚

hostŸ
"À
host is the fully qualified domain name of a network host, as defined by RFC 3986. Note the following deviations from the "host" part of the URI as defined in RFC 3986: 1. IPs are not allowed. Currently an IngressRuleValue can only apply to
   the IP in the Spec of the parent Ingress.
2. The `:` delimiter is not respected because ports are not allowed.
	  Currently the port of an Ingress is implicitly :80 for http and
	  :443 for https.
Both these may change in the future. Incoming requests are matched against the host before the IngressRuleValue. If the host is unspecified, the Ingress routes all traffic based on the specified IngressRuleValue.

host can be "precise" which is a domain name without the terminating dot of a network host (e.g. "foo.bar.com") or "wildcard", which is a domain name prefixed with a single wildcard label (e.g. "*.foo.com"). The wildcard character '*' must appear by itself as the first DNS label and matches only a single label. You cannot have a wildcard label by itself (e.g. Host == "*"). Requests will be matched against the Host field in the following way: 1. If host is precise, the request matches this rule if the http host header is equal to Host. 2. If host is a wildcard, then the request matches this rule if the http host header is to equal to the suffix (removing the first label) of the wildcard rule.≤
string
ê
httpá
;#/definitions/io.k8s.api.networking.v1.HTTPIngressRuleValue"Hhttp is a HTTP IngressRuleValue, which contains a list of http selectors
¥
.io.k8s.api.networking.v1.IngressServiceBackendÅ"CIngressServiceBackend references a Kubernetes Service as a Backend.öname≤
object ¶
x
namep"cname is the referenced service. The service must exist in the same namespace as the Ingress object.≤
string
©
port†
9#/definitions/io.k8s.api.networking.v1.ServiceBackendPort"cport of the referenced service. A port name or port number is required for a IngressServiceBackend.
á
$io.k8s.api.networking.v1.IngressSpecﬁ";IngressSpec describes the Ingress the user wishes to exist.≤
object í
ﬂ
defaultBackendÃ
5#/definitions/io.k8s.api.networking.v1.IngressBackend"ídefaultBackend is the backend that should handle requests that don't match any rule. If Rules are not specified, DefaultBackend must be specified. If DefaultBackend is not set, the handling of requests that do not match any of the rules will be up to the Ingress controller.
Î
ingressClassName÷"»ingressClassName is the name of an IngressClass cluster resource. Ingress controller implementations use this field to know whether they should be serving this Ingress resource, by a transitive connection (controller -> IngressClass -> Ingress resource). Although the `kubernetes.io/ingress.class` annotation (simple constant name) was never formally defined, it was widely supported by Ingress controllers to create a direct binding between Ingress controller and Ingress resources. Newly created Ingress resources should prefer using the field. However, even though the annotation is officially deprecated, for backwards compatibility reasons, ingress controllers should still honor that annotation if present.≤
string
Ç
rules¯"årules is a list of host rules used to configure the Ingress. If unspecified, or no rule matches, all traffic is sent to the default backend.≤
array∫6
4
2#/definitions/io.k8s.api.networking.v1.IngressRule˙#
x-kubernetes-list-type	atomic

∫
tls≤"«tls represents the TLS configuration. Currently the Ingress only supports a single TLS port, 443. If multiple members of this list specify different hosts, they will be multiplexed on the same port according to the hostname specified through the SNI TLS extension, if the ingress controller fulfilling the ingress supports SNI.≤
array∫5
3
1#/definitions/io.k8s.api.networking.v1.IngressTLS˙#
x-kubernetes-list-type	atomic

ä
&io.k8s.api.networking.v1.IngressStatusﬂ"8IngressStatus describe the current state of the Ingress.≤
object ñ
ì
loadBalancerÇ
@#/definitions/io.k8s.api.networking.v1.IngressLoadBalancerStatus">loadBalancer contains the current status of the load-balancer.
∂
#io.k8s.api.networking.v1.IngressTLSé"MIngressTLS describes the transport layer security associated with an ingress.≤
object ∞
ø
hostsµ"Úhosts is a list of hosts included in the TLS certificate. The values in this list must match the name/s used in the tlsSecret. Defaults to the wildcard host setting for the loadbalancer controller fulfilling this Ingress, if left unspecified.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

Î

secretName‹"ŒsecretName is the name of the secret used to terminate TLS traffic on port 443. Field is left optional to allow TLS routing based on SNI hostname alone. If the SNI host in a listener conflicts with the "Host" header field used by an IngressRule, the SNI host is used for termination and value of the "Host" header is used for routing.≤
string
ß
+io.k8s.api.networking.v1.ServiceBackendPort˜"8ServiceBackendPort is the service port being referenced.≤
object â
u
namem"`name is the name of the port on the Service. This is a mutually exclusive setting with "Number".≤
string
è
numberÑint32"onumber is the numerical port number (e.g. 80) on the Service. This is a mutually exclusive setting with "Name".≤	
integer˙"
x-kubernetes-map-type	atomic

÷
1io.k8s.api.scheduling.v1alpha3.TopologyConstraint†"@TopologyConstraint defines a topology constraint for a PodGroup.ökey≤
object …
∆
keyæ"∞key specifies the key of the node label representing the topology domain. All pods within the PodGroup must be colocated within the same domain instance. Different PodGroups can land on different domain instances even if they derive from the same PodGroupTemplate. Examples: "topology.kubernetes.io/rack"≤
string
≥
@io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupAllDisruptionModeo"bWorkloadPodGroupAllDisruptionMode indicates that all pods in the group must be disrupted together.≤
object
≠
Dio.k8s.api.scheduling.v1alpha3.WorkloadPodGroupBasicSchedulingPolicye"XWorkloadPodGroupBasicSchedulingPolicy indicates standard Kubernetes scheduling behavior.≤
object
Ú
=io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupDisruptionMode∞"yWorkloadPodGroupDisruptionMode defines how individual pods within a group can be disrupted. Exactly one mode must be set.≤
object Œ
û
allñ
N#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupAllDisruptionMode"Dall specifies that all pods in the group must be disrupted together.
™
singleü
Q#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupSingleDisruptionMode"Jsingle specifies that pods can be disrupted independently from each other.˙U
x-kubernetes-unions><- fields-to-discriminateBy:
    all: All
    single: Single

é
Cio.k8s.api.scheduling.v1alpha3.WorkloadPodGroupGangSchedulingPolicy∆"aWorkloadPodGroupGangSchedulingPolicy defines the parameters for gang (all-or-nothing) scheduling.≤
object ‘
—
minCountƒint32"ÆminCount is the minimum number of pods that must be scheduled at the same time for the scheduler to admit the entire group. This field is optional. If it is not specified, the controller should inject a context-specific sane default (e.g., parallelism for a Job). If set, it must be a positive integer.≤	
integer
≤
<io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupResourceClaimÒ"jWorkloadPodGroupResourceClaim references a dynamic resource claim that is shared across pods in the group.öname≤
object Ô
É
name{"nname uniquely identifies this resource claim inside the group. This field is required. It must be a DNS_LABEL.≤
string
·
resourceClaimNameÀ"ΩresourceClaimName is the name of a ResourceClaim object in the same namespace. This field is optional. If it is not specified, no resource claim is used. If set, it must be a DNS subdomain.≤
string
Ç
resourceClaimTemplateName‰"÷resourceClaimTemplateName is the name of a ResourceClaimTemplate object in the same namespace. This field is optional. If it is not specified, no resource claim template is used. If set, it must be a DNS subdomain.≤
string
«
Dio.k8s.api.scheduling.v1alpha3.WorkloadPodGroupSchedulingConstraints˛"bWorkloadPodGroupSchedulingConstraints defines leaf-level scheduling constraints, such as topology.≤
object ã
à
topology˚"Çtopology specifies desired topological placements for all pods within the pod group. If unset, no topology placement is requested.≤
array∫C
A
?#/definitions/io.k8s.api.scheduling.v1alpha3.TopologyConstraint˙#
x-kubernetes-list-type	atomic

ë
?io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupSchedulingPolicyÕ"îWorkloadPodGroupSchedulingPolicy defines the scheduling policy for a group of pods managed by a workload controller. Exactly one policy must be set.≤
object œ
∏
basicÆ
R#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupBasicSchedulingPolicy"Xbasic specifies that standard, pod-by-pod Kubernetes scheduling behavior should be used.
ë
gangà
Q#/definitions/io.k8s.api.scheduling.v1alpha3.WorkloadPodGroupGangSchedulingPolicy"3gang specifies all-or-nothing scheduling semantics.˙U
x-kubernetes-unions><- fields-to-discriminateBy:
    basic: Basic
    gang: Gang

∑
Cio.k8s.api.scheduling.v1alpha3.WorkloadPodGroupSingleDisruptionModep"cWorkloadPodGroupSingleDisruptionMode indicates that individual pods can be disrupted independently.≤
object
¬
"io.k8s.api.storage.v1.StorageClassõ"„StorageClass describes the parameters for a class of storage for which PersistentVolumes can be dynamically provisioned.

StorageClasses are non-namespaced; the name of the storage class according to etcd is in ObjectMeta.Name.öprovisioner≤
object µ
o
allowVolumeExpansionW"IallowVolumeExpansion shows whether the storage class allow volume expand.≤	
boolean
¬
allowedTopologies¨"ΩallowedTopologies restrict the node topologies where volumes can be dynamically provisioned. Each volume plugin defines its own supported topology specifications. An empty TopologySelectorTerm list means there is no topology restriction. This field is only honored by servers that enable the VolumeScheduling feature.≤
array∫9
7
5#/definitions/io.k8s.api.core.v1.TopologySelectorTerm˙#
x-kubernetes-list-type	atomic

æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
‡
metadata”
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ëmetadata is the standard object metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
ô
mountOptionsà"≈mountOptions controls the mountOptions for dynamically provisioned PersistentVolumes of this storage class. e.g. ["ro", "soft"]. Not validated - mount of the PVs will simply fail if one is invalid.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ë

parametersÇ"eparameters holds the parameters for the provisioner that should create volumes of this storage class.™
≤
string≤
object
N
provisioner?"2provisioner indicates the type of the provisioner.≤
string
°
reclaimPolicyè"ÅreclaimPolicy controls the reclaimPolicy for dynamically provisioned PersistentVolumes of this storage class. Defaults to Delete.≤
string
¯
volumeBindingMode‚"‘volumeBindingMode indicates how PersistentVolumeClaims should be provisioned and bound.  When unset, VolumeBindingImmediate is used. This field is only honored by servers that enable the VolumeScheduling feature.≤
string˙`
x-kubernetes-group-version-kind=;- group: storage.k8s.io
  kind: StorageClass
  version: v1

ö	
&io.k8s.api.storage.v1.StorageClassListÔ"4StorageClassList is a collection of storage classes.öitems≤
object ª
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
o
itemsf"#items is the list of StorageClasses≤
array∫4
2
0#/definitions/io.k8s.api.storage.v1.StorageClass
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
 
metadataΩ
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"~Standard list metadata More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙d
x-kubernetes-group-version-kindA?- group: storage.k8s.io
  kind: StorageClassList
  version: v1

ò

Wio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceColumnDefinitionº	"KCustomResourceColumnDefinition specifies a column for server side printing.önameötypeöjsonPath≤
object «
W
descriptionH";description is a human readable description of this column.≤
string
∏
format≠"üformat is an optional OpenAPI type definition for this column. The 'name' format is applied to the primary identifier column to assist in clients identifying column is the resource name. See https://github.com/OAI/OpenAPI-Specification/blob/master/versions/2.0.md#data-types for details.≤
string
™
jsonPathù"èjsonPath is a simple JSON path (i.e. with array notation) which is evaluated against each custom resource to produce the value for this column.≤
string
B
name:"-name is a human readable name for the column.≤
string
ç
priorityÄint32"Ípriority is an integer defining the relative importance of this column compared to others. Lower numbers are considered higher priority. Columns that may be omitted in limited space scenarios should be given a priority greater than 0.≤	
integer
Ø
type¶"òtype is an OpenAPI type definition for this column. See https://github.com/OAI/OpenAPI-Specification/blob/master/versions/2.0.md#data-types for details.≤
string
€
Qio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceConversionÖ"MCustomResourceConversion describes how to convert different versions of a CR.östrategy≤
object ú
…
strategyº"Æstrategy specifies how custom resources are converted between versions. Allowed values are: - `"None"`: The converter only change the apiVersion and would not touch any other field in the custom resource. - `"Webhook"`: API Server will call to an external webhook to do the conversion. Additional information
  is needed for this option. This requires spec.preserveUnknownFields to be false, and spec.conversion.webhook to be set.≤
string
Õ
webhook¡
X#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.WebhookConversion"ewebhook describes how to call the conversion webhook. Required when `strategy` is set to `"Webhook"`.
≠
Qio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition◊"îCustomResourceDefinition represents a resource that should be exposed on the API server.  Its name MUST be in the format <.spec.name>.<.spec.group>.öspec≤
object µ	
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
—
metadataƒ
=#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta"ÇStandard object's metadata More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
©
spec†
c#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionSpec"9spec describes how the user wants the resources to appear
µ
status™
e#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionStatus"Astatus indicates the actual state of the CustomResourceDefinition˙r
x-kubernetes-group-version-kindOM- group: apiextensions.k8s.io
  kind: CustomResourceDefinition
  version: v1

Ó
Zio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionConditionè"YCustomResourceDefinitionCondition contains details for the current condition of this pod.ötypeöstatus≤
object ï
•
lastTransitionTimeé
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"SlastTransitionTime last time the condition transitioned from one status to another.
e
messageZ"Mmessage is a human-readable message indicating details about last transition.≤
string
»
observedGeneration±int64"õobservedGeneration represents the .metadata.generation that the condition was set based upon. For instance, if .metadata.generation is currently 12, but the .status.conditions[x].observedGeneration is 9, the condition is out of date with respect to the current state of the instance.≤	
integer
j
reason`"Sreason is a unique, one-word, CamelCase reason for the condition's last transition.≤
string
Z
statusP"Cstatus is the status of the condition. Can be True, False, Unknown.≤
string
q
typei"\type is the type of the condition. Types include Established, NamesAccepted and Terminating.≤
string
ª

Uio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionList·	"KCustomResourceDefinitionList is a list of CustomResourceDefinition objects.öitems≤
object Ñ
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
≤
items®"6items list individual CustomResourceDefinition objects≤
array∫c
a
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinition
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard object's metadata More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata˙v
x-kubernetes-group-version-kindSQ- group: apiextensions.k8s.io
  kind: CustomResourceDefinitionList
  version: v1

¬
Vio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionNamesÁ
"XCustomResourceDefinitionNames indicates the names to serve this CustomResourceDefinitionöpluralökind≤
object Ó	
ö

categoriesã"»categories is a list of grouped resources this custom resource belongs to (e.g. 'all'). This is published in API discovery documents, and used by clients to support invocations like `kubectl get all`.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

æ
kindµ"ßkind is the serialized kind of the resource. It is normally CamelCase and singular. Custom resource instances will use this value as the `kind` attribute in API calls.≤
string
q
listKinde"XlistKind is the serialized kind of the list for this resource. Defaults to "`kind`List".≤
string
ç
pluralÇ"Ùplural is the plural name of the resource to serve. The custom resources are served under `/apis/<group>/<version>/.../<plural>`. Must match the name of the CustomResourceDefinition (in the form `<names.plural>.<group>`). Must be all lowercase.≤
string
á

shortNames¯"µshortNames are short names for the resource, exposed in API discovery documents, and used by clients to support invocations like `kubectl get <shortname>`. It must be all lowercase.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

Ä
singulart"gsingular is the singular name of the resource. It must be all lowercase. Defaults to lowercased `kind`.≤
string
Ï
Uio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionSpecí"PCustomResourceDefinitionSpec describes how a user wants their resource to appearögroupönamesöscopeöversions≤
object é
•

conversionñ
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceConversion"3conversion defines conversion settings for the CRD.
Â
group€"Õgroup is the API group of the defined custom resource. The custom resources are served under `/apis/<group>/...`. Must match the name of the CustomResourceDefinition (in the form `<names.plural>.<group>`).≤
string
¥
names™
d#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionNames"Bnames specify the resource and kind names for the custom resource.
ä
preserveUnknownFields"·preserveUnknownFields indicates that object fields which are not specified in the OpenAPI schema should be preserved when persisting to storage. apiVersion, kind, metadata and known fields inside metadata are always preserved. This field is deprecated in favor of setting `x-preserve-unknown-fields` to true in `spec.versions[*].schema.openAPIV3Schema`. See https://kubernetes.io/docs/tasks/extend-kubernetes/custom-resources/custom-resource-definitions/#field-pruning for details.≤	
boolean
õ
scopeë"Éscope indicates whether the defined custom resource is cluster- or namespace-scoped. Allowed values are `Cluster` and `Namespaced`.≤
string
ô
versionså"Ïversions is the list of all API versions of the defined custom resource. Version names are used to compute the order in which served versions are listed in API discovery. If the version string is "kube-like", it will sort above non "kube-like" version strings, which are ordered lexicographically. "Kube-like" versions start with a "v", then are followed by a number (the major version), then optionally the string "alpha" or "beta" and another number (the minor version). These are sorted first by GA > beta > alpha (where GA is a version with no suffix such as beta or alpha), and then by comparing major version, then minor version. An example sorted list of versions: v10, v2, v1, v11beta2, v10beta3, v3beta1, v12alpha1, v11alpha2, foo1, foo10.≤
array∫j
h
f#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionVersion˙#
x-kubernetes-list-type	atomic

æ

Wio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionStatus‚	"RCustomResourceDefinitionStatus indicates the state of the CustomResourceDefinition≤
object ˇ
Ù
acceptedNames‚
d#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionNames"zacceptedNames are the names that are actually being used to serve discovery. They may be different than the names in spec.
•

conditionsñ"Nconditions indicate state for particular aspects of a CustomResourceDefinition≤
array∫l
j
h#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionCondition˙'
x-kubernetes-list-map-keys	- type
˙ 
x-kubernetes-list-typemap

Y
observedGenerationCint64".The generation observed by the CRD controller.≤	
integer
Ç
storedVersionsÔ"¨storedVersions lists all versions of CustomResources that were ever persisted. Tracking these versions allows a migration path for stored versions in etcd. The field is mutable so a migration controller can finish a migration to another version (ensuring no old objects are left in storage), and then remove the rest of the versions from this list. Versions may not be removed from `spec.versions` while they exist in this list.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

≥
Xio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceDefinitionVersion÷"<CustomResourceDefinitionVersion describes a version for CRD.önameöservedöstorage≤
object Ô
◊
additionalPrinterColumns∫"õadditionalPrinterColumns specifies additional columns returned in Table output. See https://kubernetes.io/docs/reference/using-api/api-concepts/#receiving-resources-as-tables for details. If no columns are specified, a single column displaying the age of the custom resource is used.≤
array∫i
g
e#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceColumnDefinition˙#
x-kubernetes-list-type	atomic

‹

deprecatedÕ"ædeprecated indicates this version of the custom resource API is deprecated. When set to true, API requests to this version receive a warning header in the server response. Defaults to false.≤	
boolean
∞
deprecationWarningô"ãdeprecationWarning overrides the default warning returned to API clients. May only be set when `deprecated` is true. The default warning indicates this version is deprecated and recommends use of the newest served version of equal or greater stability, if one exists.≤
string
º
name≥"•name is the version name, e.g. ‚Äúv1‚Äù, ‚Äúv2beta1‚Äù, etc. The custom resources are served under this version at `/apis/<group>/<version>/...` if `served` is true.≤
string
ﬁ
schema”
_#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceValidation"pschema describes the schema used for validation, pruning, and defaulting of this version of the custom resource.
¯
selectableFields„"”selectableFields specifies paths to fields that may be used as field selectors. A maximum of 8 selectable fields are allowed. See https://kubernetes.io/docs/concepts/overview/working-with-objects/field-selectors≤
array∫Z
X
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.SelectableField˙#
x-kubernetes-list-type	atomic

h
served^"Pserved is a flag enabling/disabling this version from being served via REST APIs≤	
boolean
™
storageû"èstorage indicates this version should be used when persisting custom resources to storage. There must be exactly one version with storage=true.≤	
boolean
Œ
subresourcesΩ
a#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceSubresources"Xsubresources specify what subresources this version of the defined custom resource have.
¿
Wio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceSubresourceScale‰"^CustomResourceSubresourceScale defines how to serve the scale subresource for CustomResources.öspecReplicasPathöstatusReplicasPath≤
object Õ
·
labelSelectorPathÀ"ΩlabelSelectorPath defines the JSON path inside of a custom resource that corresponds to Scale `status.selector`. Only JSON paths without the array notation are allowed. Must be a JSON Path under `.status` or `.spec`. Must be set to work with HorizontalPodAutoscaler. The field pointed by this JSON path must be a string field (not a complex selector struct) which contains a serialized label selector in string form. More info: https://kubernetes.io/docs/tasks/access-kubernetes-api/custom-resources/custom-resource-definitions#scale-subresource If there is no value under the given path in the custom resource, the `status.selector` value in the `/scale` subresource will default to the empty string.≤
string
„
specReplicasPathŒ"¿specReplicasPath defines the JSON path inside of a custom resource that corresponds to Scale `spec.replicas`. Only JSON paths without the array notation are allowed. Must be a JSON Path under `.spec`. If there is no value under the given path in the custom resource, the `/scale` subresource will return an error on GET.≤
string
Ä
statusReplicasPathÈ"€statusReplicasPath defines the JSON path inside of a custom resource that corresponds to Scale `status.replicas`. Only JSON paths without the array notation are allowed. Must be a JSON Path under `.status`. If there is no value under the given path in the custom resource, the `status.replicas` value in the `/scale` subresource will default to 0.≤
string
∞
Xio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceSubresourceStatus”"≈CustomResourceSubresourceStatus defines how to serve the status subresource for CustomResources. Status is represented by the `.status` JSON path inside of a CustomResource. When set, * exposes a /status subresource for the custom resource * PUT requests to the /status subresource take a custom resource object, and ignore changes to anything except the status stanza * PUT/POST/PATCH requests to the custom resource ignore changes to the status stanza≤
object
Í
Sio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceSubresourcesí"YCustomResourceSubresources defines the status and scale subresources for CustomResources.≤
object ®
È
scaleﬂ
e#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceSubresourceScale"vscale indicates the custom resource should serve a `/scale` subresource that returns an `autoscaling/v1` Scale object.
π
statusÆ
f#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceSubresourceStatus"√status indicates the custom resource should serve a `/status` subresource. When enabled: 1. requests to the custom resource primary endpoint ignore changes to the `status` stanza of the object. 2. requests to the custom resource `/status` subresource ignore changes to anything other than the `status` stanza of the object.

Qio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.CustomResourceValidationö"MCustomResourceValidation is a list of validation methods for CustomResources.≤
object º
π
openAPIV3Schema•
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps"KopenAPIV3Schema is the OpenAPI v3 schema to use for validation and pruning.
Ï
Nio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.ExternalDocumentationô"YExternalDocumentation allows referencing an external resource for extended documentation.≤
object 0

description≤
string

url≤
string
“
=io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONê"çJSON represents any valid JSON value. These types are supported: bool, int64, float64, string, []interface{}, map[string]interface{} and nil.
ÈD
Hio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsúD"[JSONSchemaProps is a JSON-Schema following Specification Draft 4 (http://json-schema.org/).≤
object ∞C

$ref≤
string

$schema≤
string
q
additionalItems^
\#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsOrBool
v
additionalProperties^
\#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsOrBool
ó
allOfç≤
array∫Z
X
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps˙#
x-kubernetes-list-type	atomic

ó
anyOfç≤
array∫Z
X
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps˙#
x-kubernetes-list-type	atomic

ù
defaultë
K#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSON"¡default is a default value for undefined object fields. Defaulting is a beta feature under the CustomResourceDefaulting feature gate. Defaulting requires spec.preserveUnknownFields to be false.
w
definitionsh™Z
X
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps≤
object
Ö
dependenciesu™g
e
c#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsOrStringArray≤
object

description≤
string
ã
enumÇ≤
array∫O
M
K#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSON˙#
x-kubernetes-list-type	atomic

X
exampleM
K#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSON
 
exclusiveMaximum≤	
boolean
 
exclusiveMinimum≤	
boolean
n
externalDocs^
\#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.ExternalDocumentation
ª
format∞"¢format is an OpenAPI v3 format string. Unknown formats are ignored. The following formats are validated:

- bsonobjectid: a bson object ID, i.e. a 24 characters hex string - uri: an URI as parsed by Golang net/url.ParseRequestURI - email: an email address as parsed by Golang net/mail.ParseAddress - hostname: a valid representation for an Internet host name, as defined by RFC 1034, section 3.1 [RFC1034]. - ipv4: an IPv4 IP as parsed by Golang net.ParseIP - ipv6: an IPv6 IP as parsed by Golang net.ParseIP - cidr: a CIDR as parsed by Golang net.ParseCIDR - mac: a MAC address as parsed by Golang net.ParseMAC - uuid: an UUID that allows uppercase defined by the regex (?i)^[0-9a-f]{8}-?[0-9a-f]{4}-?[0-9a-f]{4}-?[0-9a-f]{4}-?[0-9a-f]{12}$ - uuid3: an UUID3 that allows uppercase defined by the regex (?i)^[0-9a-f]{8}-?[0-9a-f]{4}-?3[0-9a-f]{3}-?[0-9a-f]{4}-?[0-9a-f]{12}$ - uuid4: an UUID4 that allows uppercase defined by the regex (?i)^[0-9a-f]{8}-?[0-9a-f]{4}-?4[0-9a-f]{3}-?[89ab][0-9a-f]{3}-?[0-9a-f]{12}$ - uuid5: an UUID5 that allows uppercase defined by the regex (?i)^[0-9a-f]{8}-?[0-9a-f]{4}-?5[0-9a-f]{3}-?[89ab][0-9a-f]{3}-?[0-9a-f]{12}$ - isbn: an ISBN10 or ISBN13 number string like "0321751043" or "978-0321751041" - isbn10: an ISBN10 number string like "0321751043" - isbn13: an ISBN13 number string like "978-0321751041" - creditcard: a credit card number defined by the regex ^(?:4[0-9]{12}(?:[0-9]{3})?|5[1-5][0-9]{14}|6(?:011|5[0-9][0-9])[0-9]{12}|3[47][0-9]{13}|3(?:0[0-5]|[68][0-9])[0-9]{11}|(?:2131|1800|35\\d{3})\\d{11})$ with any non digit characters mixed in - ssn: a U.S. social security number following the regex ^\\d{3}[- ]?\\d{2}[- ]?\\d{4}$ - hexcolor: an hexadecimal color code like "#FFFFFF: following the regex ^#?([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$ - rgbcolor: an RGB color code like rgb like "rgb(255,255,2559" - byte: base64 encoded binary data - password: any kind of string - date: a date string like "2006-01-02" as defined by full-date in RFC3339 - duration: a duration string like "22 ns" as parsed by Golang time.ParseDuration or compatible with Scala duration format - datetime: a date time string like "2014-12-15T19:30:20.000Z" as defined by date-time in RFC3339.≤
string

id≤
string
h
items_
]#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsOrArray

maxItemsint64≤	
integer
 
	maxLengthint64≤	
integer
$
maxPropertiesint64≤	
integer

maximumdouble≤
number

minItemsint64≤	
integer
 
	minLengthint64≤	
integer
$
minPropertiesint64≤	
integer

minimumdouble≤
number
!

multipleOfdouble≤
number
_
notX
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps

nullable≤	
boolean
ó
oneOfç≤
array∫Z
X
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps˙#
x-kubernetes-list-type	atomic


pattern≤
string
}
patternPropertiesh™Z
X
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps≤
object
v

propertiesh™Z
X
V#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaProps≤
object
L
required@≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic


title≤
string

type≤
string

uniqueItems≤	
boolean
”
x-kubernetes-embedded-resource∞"°x-kubernetes-embedded-resource defines that the value is an embedded Kubernetes runtime.Object, with TypeMeta and ObjectMeta. The type must be object. It is allowed to further restrict the embedded object. kind, apiVersion and metadata are validated automatically. x-kubernetes-preserve-unknown-fields is allowed to be true, but does not have to be if the object is fully specified (up to kind, apiVersion, metadata).≤	
boolean
á
x-kubernetes-int-or-stringË"Ÿx-kubernetes-int-or-string specifies that this value is either an integer or a string. If this is true, an empty type is allowed and type as child of anyOf is permitted if following one of the following patterns:

1) anyOf:
   - type: integer
   - type: string
2) allOf:
   - anyOf:
     - type: integer
     - type: string
   - ... zero or more≤	
boolean
—
x-kubernetes-list-map-keys≤"Ôx-kubernetes-list-map-keys annotates an array with the x-kubernetes-list-type `map` by specifying the keys used as the index of the map.

This tag MUST only be used on lists that have the "x-kubernetes-list-type" extension set to "map". Also, the values specified for this attribute must be a scalar typed field of the child structure (no nesting is supported).

The properties specified must either be required or have a default value, to ensure those properties are present for all list items.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ﬁ
x-kubernetes-list-type√"µx-kubernetes-list-type annotates an array to further describe its topology. This extension must only be used on lists and may have 3 possible values:

1) `atomic`: the list is treated as a single entity, like a scalar.
     Atomic lists will be entirely replaced when updated. This extension
     may be used on any type of list (struct, scalar, ...).
2) `set`:
     Sets are lists that must not have multiple items with the same value. Each
     value must be a scalar, an object with x-kubernetes-map-type `atomic` or an
     array with x-kubernetes-list-type `atomic`.
3) `map`:
     These lists are like maps in that their elements have a non-index key
     used to identify them. Order is preserved upon merge. The map tag
     must only be used on a list with elements of type object.
Defaults to atomic for arrays.≤
string
†
x-kubernetes-map-typeÜ"¯x-kubernetes-map-type annotates an object to further describe its topology. This extension must only be used when type is object and may have 2 possible values:

1) `granular`:
     These maps are actual maps (key-value pairs) and each fields are independent
     from each other (they can each be manipulated by separate actors). This is
     the default behaviour for all maps.
2) `atomic`: the list is treated as a single entity, like a scalar.
     Atomic maps will be entirely replaced when updated.≤
string
ò
$x-kubernetes-preserve-unknown-fieldsÔ"‡x-kubernetes-preserve-unknown-fields stops the API server decoding step from pruning fields which are not specified in the validation schema. This affects fields recursively, but switches back to normal pruning behaviour if nested properties or additionalProperties are specified in the schema. This can either be true or undefined. False is forbidden.≤	
boolean
ã
x-kubernetes-validationsÓ"ex-kubernetes-validations describes a list of validation rules written in the CEL expression language.≤
array∫Y
W
U#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.ValidationRule˙'
x-kubernetes-list-map-keys	- rule
˙ 
x-kubernetes-list-typemap
˙'
x-kubernetes-patch-merge-keyrule
˙'
x-kubernetes-patch-strategymerge

Ì
Oio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsOrArrayô"ñJSONSchemaPropsOrArray represents a value that can either be a JSONSchemaProps or an array of JSONSchemaProps. Mainly here for serialization purposes.
√
Nio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsOrBoolq"oJSONSchemaPropsOrBool represents JSONSchemaProps or a boolean value. Defaults to true for the boolean property.
ß
Uio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.JSONSchemaPropsOrStringArrayN"LJSONSchemaPropsOrStringArray represents a JSONSchemaProps or a string array.
â
Hio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.SelectableFieldº"YSelectableField specifies the JSON path of a field that may be used with field selectors.öjsonPath≤
object «
ƒ
jsonPath∑"©jsonPath is a simple JSON path which is evaluated against each custom resource to produce a field selector value. Only JSON paths without the array notation are allowed. Must point to a field of type string, boolean or integer. Types with enum values and strings with formats are allowed. If jsonPath refers to absent field in a resource, the jsonPath evaluates to an empty string. Must not point to metdata fields. Required.≤
string
Ë
Iio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.ServiceReferenceö";ServiceReference holds a reference to Service.legacy.k8s.ioö	namespaceöname≤
object ª
>
name6")name is the name of the service. Required≤
string
M
	namespace@"3namespace is the namespace of the service. Required≤
string
Y
pathQ"Dpath is an optional URL path at which the webhook will be contacted.≤
string
Œ
port≈int32"Øport is an optional service port at which the webhook will be contacted. `port` should be a valid port number (1-65535, inclusive). Defaults to 443 for backward compatibility.≤	
integer
„>
Gio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.ValidationRuleó>"RValidationRule describes a validation rule written in the CEL expression language.örule≤
object ≠=
Á
	fieldPathŸ"ÀfieldPath represents the field path returned when the validation fails. It must be a relative JSON path (i.e. with array notation) scoped to the location of this x-kubernetes-validations extension in the schema and refer to an existing field. e.g. when validation checks if a specific attribute `foo` under a map `testMap`, the fieldPath could be set to `.testMap.foo` If the validation checks two lists must have unique attributes, the fieldPath could be set to either of the list: e.g. `.testList` It does not support list numeric index. It supports child operation to refer to an existing field currently. Refer to [JSONPath support in Kubernetes](https://kubernetes.io/docs/reference/kubectl/jsonpath/) for more info. Numeric index of array is not supported. For field name which contains special characters, use `['specialName']` to refer the field name. e.g. for attribute `foo.34$` appears in a list `testList`, the fieldPath could be set to `.testList['foo.34$']`≤
string
£
messageó"âMessage represents the message displayed when validation fails. The message is required if the Rule contains line breaks. The message must not contain line breaks. If unset, the message is "failed rule: {Rule}". e.g. "must be a URL with the host matching spec.host"≤
string
ú
messageExpressionÜ"¯MessageExpression declares a CEL expression that evaluates to the validation failure message that is returned when this rule fails. Since messageExpression is used as a failure message, it must evaluate to a string. If both message and messageExpression are present on a rule, then messageExpression will be used if validation fails. If messageExpression results in a runtime error, the runtime error is logged, and the validation failure message is produced as if the messageExpression field were unset. If messageExpression evaluates to an empty string, a string with only spaces, or a string that contains line breaks, then the validation failure message will also be produced as if the messageExpression field were unset, and the fact that messageExpression produced an empty string/string with only spaces/string with line breaks will be logged. messageExpression has access to all the same variables as the rule; the only difference is the return type. Example: "x must be less than max ("+string(self.max)+")"≤
string
Ò
optionalOldSelf›"ŒoptionalOldSelf is used to opt a transition rule into evaluation even when the object is first created, or if the old object is missing the value.

When enabled `oldSelf` will be a CEL optional whose value will be `None` if there is no old value, or when the object is initially created.

You may check for presence of oldSelf using `oldSelf.hasValue()` and unwrap it after checking using `oldSelf.value()`. Check the CEL documentation for Optional types for more information: https://pkg.go.dev/github.com/google/cel-go/cel#OptionalTypes

May not be set unless `oldSelf` is used in `rule`.≤	
boolean
À
reason¿"≤reason provides a machine-readable validation failure reason that is returned to the caller when a request fails this validation rule. The HTTP status code returned to the caller will match the reason of the reason of the first failed validation rule. The currently supported reasons are: "FieldValueInvalid", "FieldValueForbidden", "FieldValueRequired", "FieldValueDuplicate". If not set, default to use "FieldValueInvalid". All future added reasons must be accepted by clients when reading this value and unknown reasons should be treated as FieldValueInvalid.≤
string
π!
rule∞!"¢!Rule represents the expression which will be evaluated by CEL. ref: https://github.com/google/cel-spec The Rule is scoped to the location of the x-kubernetes-validations extension in the schema. The `self` variable in the CEL expression is bound to the scoped value. Example: - Rule scoped to the root of a resource with a status subresource: {"rule": "self.status.actual <= self.spec.maxDesired"}

If the Rule is scoped to an object with properties, the accessible properties of the object are field selectable via `self.field` and field presence can be checked via `has(self.field)`. Null valued fields are treated as absent fields in CEL expressions. If the Rule is scoped to an object with additionalProperties (i.e. a map) the value of the map are accessible via `self[mapKey]`, map containment can be checked via `mapKey in self` and all entries of the map are accessible via CEL macros and functions such as `self.all(...)`. If the Rule is scoped to an array, the elements of the array are accessible via `self[i]` and also by macros and functions. If the Rule is scoped to a scalar, `self` is bound to the scalar value. Examples: - Rule scoped to a map of objects: {"rule": "self.components['Widget'].priority < 10"} - Rule scoped to a list of integers: {"rule": "self.values.all(value, value >= 0 && value < 100)"} - Rule scoped to a string value: {"rule": "self.startsWith('kube')"}

The `apiVersion`, `kind`, `metadata.name` and `metadata.generateName` are always accessible from the root of the object and from any x-kubernetes-embedded-resource annotated objects. No other metadata properties are accessible.

Unknown data preserved in custom resources via x-kubernetes-preserve-unknown-fields is not accessible in CEL expressions. This includes: - Unknown field values that are preserved by object schemas with x-kubernetes-preserve-unknown-fields. - Object properties where the property schema is of an "unknown type". An "unknown type" is recursively defined as:
  - A schema with no type and x-kubernetes-preserve-unknown-fields set to true
  - An array where the items schema is of an "unknown type"
  - An object where the additionalProperties schema is of an "unknown type"

Only property names of the form `[a-zA-Z_.-/][a-zA-Z0-9_.-/]*` are accessible. Accessible property names are escaped according to the following rules when accessed in the expression: - '__' escapes to '__underscores__' - '.' escapes to '__dot__' - '-' escapes to '__dash__' - '/' escapes to '__slash__' - Property names that exactly match a CEL RESERVED keyword escape to '__{keyword}__'. The keywords are:
	  "true", "false", "null", "in", "as", "break", "const", "continue", "else", "for", "function", "if",
	  "import", "let", "loop", "package", "namespace", "return".
Examples:
  - Rule accessing a property named "namespace": {"rule": "self.__namespace__ > 0"}
  - Rule accessing a property named "x-prop": {"rule": "self.x__dash__prop > 0"}
  - Rule accessing a property named "redact__d": {"rule": "self.redact__underscores__d > 0"}

Equality on arrays with x-kubernetes-list-type of 'set' or 'map' ignores element order, i.e. [1, 2] == [2, 1]. Concatenation on arrays with x-kubernetes-list-type use the semantics of the list type:
  - 'set': `X + Y` performs a union where the array positions of all elements in `X` are preserved and
    non-intersecting elements in `Y` are appended, retaining their partial order.
  - 'map': `X + Y` performs a merge where the array positions of all keys in `X` are preserved but the values
    are overwritten by values in `Y` when the key sets of `X` and `Y` intersect. Elements in `Y` with
    non-intersecting keys are appended, retaining their partial order.

If `rule` makes use of the `oldSelf` variable it is implicitly a `transition rule`.

By default, the `oldSelf` variable is the same type as `self`. When `optionalOldSelf` is true, the `oldSelf` variable is a CEL optional
 variable whose value() is the same type as `self`.
See the documentation for the `optionalOldSelf` field for details.

Transition rules by default are applied only on UPDATE requests and are skipped if an old value could not be found. You can opt a transition rule into unconditional evaluation by setting `optionalOldSelf` to true.≤
string
ç
Lio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.WebhookClientConfigº"WWebhookClientConfig contains the information to make a TLS connection with the webhook.≤
object ‘
√
caBundle∂byte"¢caBundle is a PEM encoded CA bundle which will be used to validate the webhook's server certificate. If unspecified, system trust roots on the apiserver are used.≤
string
ñ
serviceä
W#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.ServiceReference"Æservice is a reference to the service for this webhook. Either service or url must be specified.

If the webhook is running within the cluster, then you should use `service`.
Ú
urlÍ"‹url gives the location of the webhook, in standard URL form (`scheme://host:port/path`). Exactly one of `url` or `service` must be specified.

The `host` should not refer to a service running in the cluster; use the `service` field instead. The host might be resolved via external DNS in some apiservers (e.g., `kube-apiserver` cannot resolve in-cluster DNS as that would be a layering violation). `host` may also be an IP address.

Please note that using `localhost` or `127.0.0.1` as a `host` is risky unless you take great care to run this webhook on all hosts which run an apiserver which might need to make calls to this webhook. Such installs are likely to be non-portable, i.e., not easy to turn up in a new cluster.

The scheme must be "https"; the URL must begin with "https://".

A path is optional, and if present may be any string permissible in a URL. You may use the path to pass an arbitrary string to the webhook, for example, a cluster identifier.

Attempting to use a user or basic auth e.g. "user:password@" is not allowed. Fragments ("#...") and query parameters ("?...") are not allowed, either.≤
string
©
Jio.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.WebhookConversion⁄"<WebhookConversion describes how to call a conversion webhooköconversionReviewVersions≤
object Ú
≈
clientConfig¥
Z#/definitions/io.k8s.apiextensions-apiserver.pkg.apis.apiextensions.v1.WebhookClientConfig"VclientConfig is the instructions for how to call the webhook if strategy is `Webhook`.
ß
conversionReviewVersionsä"«conversionReviewVersions is an ordered list of preferred `ConversionReview` versions the Webhook expects. The API server will use the first version in the list which it supports. If none of the versions specified in this list are supported by API server, conversion will fail for the custom resource. If a persisted Webhook configuration specifies allowed versions and does not include any versions known to the API Server, calls to the webhook will fail.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

û
-io.k8s.apimachinery.pkg.api.resource.QuantityÏ"ﬁQuantity is a fixed-point representation of a number. It provides convenient marshaling/unmarshaling in JSON and YAML, in addition to String() and AsInt64() accessors.

The serialization format is:

``` <quantity>        ::= <signedNumber><suffix>

	(Note that <suffix> may be empty, from the "" case in <decimalSI>.)

<digit>           ::= 0 | 1 | ... | 9 <digits>          ::= <digit> | <digit><digits> <number>          ::= <digits> | <digits>.<digits> | <digits>. | .<digits> <sign>            ::= "+" | "-" <signedNumber>    ::= <number> | <sign><number> <suffix>          ::= <binarySI> | <decimalExponent> | <decimalSI> <binarySI>        ::= Ki | Mi | Gi | Ti | Pi | Ei

	(International System of units; See: http://physics.nist.gov/cuu/Units/binary.html)

<decimalSI>       ::= m | "" | k | M | G | T | P | E

	(Note that 1024 = 1Ki but 1000 = 1k; I didn't choose the capitalization.)

<decimalExponent> ::= "e" <signedNumber> | "E" <signedNumber> ```

No matter which of the three exponent forms is used, no quantity may represent a number greater than 2^63-1 in magnitude, nor may it have more than 3 decimal places. Numbers larger or more precise will be capped or rounded up. (E.g.: 0.1m will rounded up to 1m.) This may be extended in the future if we require larger or smaller quantities.

When a Quantity is parsed from a string, it will remember the type of suffix it had, and will use the same type again when it is serialized.

Before serializing, Quantity will be put in "canonical form". This means that Exponent/suffix will be adjusted up or down (with a corresponding increase or decrease in Mantissa) such that:

- No precision is lost - No fractional digits will be emitted - The exponent (or suffix) is as large as possible.

The sign will be omitted unless the number is negative.

Examples:

- 1.5 will be serialized as "1500m" - 1.5Gi will be serialized as "1536Mi"

Note that the quantity will NEVER be internally represented by a floating point number. That is the whole point of this exercise.

Non-canonical values will still parse as long as they are well formed, but will be re-emitted in their canonical form. (So always use canonical form, or don't diff.)

This format is intended to make it difficult to use these numbers without writing some sort of special handling code in the hopes that that will cause implementors to also use a fixed point implementation.≤
string
‘
-io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup¢"YAPIGroup contains the name, the supported versions, and the preferred version of a group.önameöversions≤
object ”
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
3
name+"name is the name of the group.≤
string
«
preferredVersion≤
K#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.GroupVersionForDiscovery"cpreferredVersion is the version preferred by the API server, which probably is the storage version.
é
serverAddressByClientCIDRsÔ"Èa map of client CIDR to server address that is serving this group. This is to help clients reach servers in the most network-efficient way possible. Clients can use the appropriate server address as per the CIDR that they match. In case of multiple matches, clients should use the longest matching CIDR. The server returns only those CIDRs that it thinks that the client can match. For example: the master will return an internal IP CIDR only, if the client reaches the server using an internal IP. Server looks at X-Forwarded-For header or X-Real-Ip header or request.RemoteAddr (in that order) to get the client IP.≤
array∫P
N
L#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ServerAddressByClientCIDR˙#
x-kubernetes-list-type	atomic

√
versions∂"2versions are the versions supported in this group.≤
array∫O
M
K#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.GroupVersionForDiscovery˙#
x-kubernetes-list-type	atomic
˙P
x-kubernetes-group-version-kind-+- group: ""
  kind: APIGroup
  version: v1

ï
1io.k8s.apimachinery.pkg.apis.meta.v1.APIGroupListﬂ"RAPIGroupList is a list of APIGroup, to allow clients to discover the API at /apis.ögroups≤
object ú
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
ú
groupsë"groups is a list of APIGroup.≤
array∫?
=
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIGroup˙#
x-kubernetes-list-type	atomic

π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string˙T
x-kubernetes-group-version-kind1/- group: ""
  kind: APIGroupList
  version: v1

Í
0io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceµ"JAPIResource specifies the name of a resource and whether it is namespaced.önameösingularNameö
namespacedökindöverbs≤
object ®
§

categoriesï"Scategories is a list of the grouped resources this resource belongs to (e.g. 'all')≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

«
groupΩ"Øgroup is the preferred group of the resource.  Empty implies the group of the containing resource list. For subresources, this may have a different value, for example: Scale".≤
string
d
kind\"Okind is the kind for the resource (e.g. 'Foo' is the kind for a resource 'foo')≤
string
=
name5"(name is the plural name of the resource.≤
string
T

namespacedF"8namespaced indicates if a resource is namespaced or not.≤	
boolean
è

shortNamesÄ">shortNames is a list of suggested short names of the resource.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

û
singularNameç"ˇsingularName is the singular name of the resource.  This allows clients to handle plural and singular opaquely. The singularName is more correct for reporting status on a single item and both singular and plural are allowed from the kubectl CLI interface.≤
string
Ã
storageVersionHashµ"ßThe hash value of the storage version, the version this resource is converted to when written to the data store. Value must be treated as opaque by clients. Only equality comparison on the value is valid. This is an alpha feature and may change or be removed in the future. The field is populated by the apiserver only if the StorageVersionHash feature gate is enabled. This field will remain optional even if it graduates.≤
string
´
verbs°"Ñverbs is a list of supported kube verbs (this includes get, list, watch, create, update, patch, delete, deletecollection, and proxy)≤
array∫
≤
string
â
version˝"Ôversion is the preferred version of the resource.  Empty implies the version of the containing resource list For subresources, this may have a different value, for example: v1 (while inside a v1beta1 version of the core resource's group)".≤
string
î

4io.k8s.apimachinery.pkg.apis.meta.v1.APIResourceList€	"¶APIResourceList is a list of APIResource, it is used to expose the name of the resources supported in a specific group and version, and if the resource is namespaced.ögroupVersionö	resources≤
object Æ
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
_
groupVersionO"BgroupVersion is the group and version this APIResourceList is for.≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
Õ
	resourcesø"Hresources contains the name of the resources and if they are namespaced.≤
array∫B
@
>#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.APIResource˙#
x-kubernetes-list-type	atomic
˙W
x-kubernetes-group-version-kind42- group: ""
  kind: APIResourceList
  version: v1

·
0io.k8s.apimachinery.pkg.apis.meta.v1.APIVersions¨"çAPIVersions lists the versions that are available, to allow clients to discover the API at /api, which is the root path of the legacy v1 API.översionsöserverAddressByClientCIDRs≤
object è
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
é
serverAddressByClientCIDRsÔ"Èa map of client CIDR to server address that is serving this group. This is to help clients reach servers in the most network-efficient way possible. Clients can use the appropriate server address as per the CIDR that they match. In case of multiple matches, clients should use the longest matching CIDR. The server returns only those CIDRs that it thinks that the client can match. For example: the master will return an internal IP CIDR only, if the client reaches the server using an internal IP. Server looks at X-Forwarded-For header or X-Real-Ip header or request.RemoteAddr (in that order) to get the client IP.≤
array∫P
N
L#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ServerAddressByClientCIDR˙#
x-kubernetes-list-type	atomic


versionss"1versions are the api versions that are available.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic
˙S
x-kubernetes-group-version-kind0.- group: ""
  kind: APIVersions
  version: v1

Ÿ
.io.k8s.apimachinery.pkg.apis.meta.v1.Condition¶"TCondition contains details for one aspect of the current state of this API Resource.ötypeöstatusölastTransitionTimeöreasonömessage≤
object â

∏
lastTransitionTime°
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"ÂlastTransitionTime is the last time the condition transitioned from one status to another. This should be when the underlying condition changed.  If that is not known, then using the time when the API field changed is acceptable.
Å
messagev"imessage is a human readable message indicating details about the transition. This may be an empty string.≤
string
»
observedGeneration±int64"õobservedGeneration represents the .metadata.generation that the condition was set based upon. For instance, if .metadata.generation is currently 12, but the .status.conditions[x].observedGeneration is 9, the condition is out of date with respect to the current state of the instance.≤	
integer
ÿ
reasonÕ"øreason contains a programmatic identifier indicating the reason for the condition's last transition. Producers of specific condition types may define expected values and meanings for this field, and whether the values are considered a guaranteed API. The value should be a CamelCase string. This field may not be empty.≤
string
L
statusB"5status of the condition, one of True, False, Unknown.≤
string
T
typeL"?type of condition in CamelCase or in foo.example.com/CamelCase.≤
string
ä:
2io.k8s.apimachinery.pkg.apis.meta.v1.DeleteOptions”9":DeleteOptions may be provided when deleting an API object.≤
object –
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
∆
dryRunª"¯When present, indicates that modifications should not be persisted. An invalid or unrecognized dryRun directive will result in an error response and no further processing of the request. Valid values are: - All: all dry run stages will be processed≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

ﬁ
gracePeriodSeconds«int64"±The duration in seconds before the object should be deleted. Value must be non-negative integer. The value zero indicates delete immediately. If this value is nil, the default grace period for the specified type will be used. Defaults to a per object value if not specified. zero means delete immediately.≤	
integer
ú
0ignoreStoreReadErrorWithClusterBreakingPotentialÁ"ÿif set to true, it will trigger an unsafe deletion of the resource in case the normal deletion flow fails with a corrupt object error. A resource is considered corrupt if it can not be retrieved from the underlying storage successfully because of a) its data can not be transformed e.g. decryption failure, or b) it fails to decode into an object. NOTE: unsafe deletion ignores finalizer constraints, skips precondition checks, and removes the object from the storage. WARNING: This may potentially break the cluster if the workload associated with the resource being unsafe-deleted relies on normal deletion flow. Use only if you REALLY know what you are doing. The default value is false, and the user must opt in to enable it≤	
boolean
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
ƒ
orphanDependentsØ"†Deprecated: please use the PropagationPolicy, this field will be deprecated in 1.7. Should the dependent objects be orphaned. If true/false, the "orphan" finalizer will be added to/removed from the object's finalizers list. Either this field or PropagationPolicy may be set, but not both.≤	
boolean
¬
preconditions∞
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Preconditions"lMust be fulfilled before a deletion is carried out. If not possible, a 409 Conflict status will be returned.
˚
propagationPolicyÂ"◊Whether and how garbage collection will be performed. Either this field or OrphanDependents may be set, but not both. The default policy is decided by the existing finalizer set in the metadata.finalizers and the resource-specific default policy. Acceptable values are: 'Orphan' - orphan the dependents; 'Background' - allow the garbage collector to delete the dependents in the background; 'Foreground' - a cascading policy that deletes all dependents in the foreground.≤
string˙¥ 
x-kubernetes-group-version-kindê ç - group: ""
  kind: DeleteOptions
  version: v1
- group: admission.k8s.io
  kind: DeleteOptions
  version: v1
- group: admission.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: admissionregistration.k8s.io
  kind: DeleteOptions
  version: v1
- group: admissionregistration.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: admissionregistration.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: apiextensions.k8s.io
  kind: DeleteOptions
  version: v1
- group: apiextensions.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: apiregistration.k8s.io
  kind: DeleteOptions
  version: v1
- group: apiregistration.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: apps
  kind: DeleteOptions
  version: v1
- group: apps
  kind: DeleteOptions
  version: v1beta1
- group: apps
  kind: DeleteOptions
  version: v1beta2
- group: authentication.k8s.io
  kind: DeleteOptions
  version: v1
- group: authentication.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: authentication.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: authorization.k8s.io
  kind: DeleteOptions
  version: v1
- group: authorization.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: autoscaling
  kind: DeleteOptions
  version: v1
- group: autoscaling
  kind: DeleteOptions
  version: v2
- group: batch
  kind: DeleteOptions
  version: v1
- group: batch
  kind: DeleteOptions
  version: v1beta1
- group: certificates.k8s.io
  kind: DeleteOptions
  version: v1
- group: certificates.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: certificates.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: coordination.k8s.io
  kind: DeleteOptions
  version: v1
- group: coordination.k8s.io
  kind: DeleteOptions
  version: v1alpha2
- group: coordination.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: discovery.k8s.io
  kind: DeleteOptions
  version: v1
- group: discovery.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: events.k8s.io
  kind: DeleteOptions
  version: v1
- group: events.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: extensions
  kind: DeleteOptions
  version: v1beta1
- group: flowcontrol.apiserver.k8s.io
  kind: DeleteOptions
  version: v1
- group: flowcontrol.apiserver.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: flowcontrol.apiserver.k8s.io
  kind: DeleteOptions
  version: v1beta2
- group: flowcontrol.apiserver.k8s.io
  kind: DeleteOptions
  version: v1beta3
- group: imagepolicy.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: internal.apiserver.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: lifecycle.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: networking.k8s.io
  kind: DeleteOptions
  version: v1
- group: networking.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: node.k8s.io
  kind: DeleteOptions
  version: v1
- group: node.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: node.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: policy
  kind: DeleteOptions
  version: v1
- group: policy
  kind: DeleteOptions
  version: v1beta1
- group: rbac.authorization.k8s.io
  kind: DeleteOptions
  version: v1
- group: rbac.authorization.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: rbac.authorization.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: resource.k8s.io
  kind: DeleteOptions
  version: v1
- group: resource.k8s.io
  kind: DeleteOptions
  version: v1alpha3
- group: resource.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: resource.k8s.io
  kind: DeleteOptions
  version: v1beta2
- group: scheduling.k8s.io
  kind: DeleteOptions
  version: v1
- group: scheduling.k8s.io
  kind: DeleteOptions
  version: v1alpha3
- group: scheduling.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: storage.k8s.io
  kind: DeleteOptions
  version: v1
- group: storage.k8s.io
  kind: DeleteOptions
  version: v1alpha1
- group: storage.k8s.io
  kind: DeleteOptions
  version: v1beta1
- group: storagemigration.k8s.io
  kind: DeleteOptions
  version: v1
- group: storagemigration.k8s.io
  kind: DeleteOptions
  version: v1beta1

Ì
=io.k8s.apimachinery.pkg.apis.meta.v1.FieldSelectorRequirement´"tFieldSelectorRequirement is a selector that contains values, a key, and an operator that relates the key and values.ökeyöoperator≤
object ï
R
keyK">key is the field selector key that the requirement applies to.≤
string
∫
operator≠"üoperator represents a key's relationship to a set of values. Valid operators are In, NotIn, Exists, DoesNotExist. The list of operators may grow in the future.≤
string
Å
valuesˆ"≥values is an array of string values. If the operator is In or NotIn, the values array must be non-empty. If the operator is Exists or DoesNotExist, the values array must be empty.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

î
-io.k8s.apimachinery.pkg.apis.meta.v1.FieldsV1‚"‘FieldsV1 stores a set of fields in a data structure like a Trie, in JSON format.

Each key is either a '.' representing the field itself, and will always map to an empty set, or a string representing a sub-field or item. The string will follow one of these four formats: 'f:<name>', where <name> is the name of a field in a struct, or key in a map 'v:<value>', where <value> is the exact json formatted value of a list item 'i:<index>', where <index> is position of a item in a list 'k:<keys>', where <keys> is a map of  a list item's key fields to their unique values If a key maps to an empty Fields value, the field that key represents is part of the set.

The exact format is defined in sigs.k8s.io/structured-merge-diff≤
object
Ë
=io.k8s.apimachinery.pkg.apis.meta.v1.GroupVersionForDiscovery¶"wGroupVersion contains the "group/version" and "version" string of a version. It is made a struct to keep extensibility.ögroupVersionöversion≤
object Ö
i
groupVersionY"LgroupVersion specifies the API group and version in the form "group/version"≤
string
ó
versionã"~version specifies the version in the form of "version". This is to save the clients the trouble of splitting the GroupVersion.≤
string
€
2io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelector§"ÀA label selector is a label query over a set of resources. The result of matchLabels and matchExpressions are ANDed. An empty label selector matches all objects. A null label selector matches no objects.≤
object ¢
Ô
matchExpressions⁄"VmatchExpressions is a list of label selector requirements. The requirements are ANDed.≤
array∫O
M
K#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelectorRequirement˙#
x-kubernetes-list-type	atomic

≠
matchLabelsù"ˇmatchLabels is a map of {key,value} pairs. A single {key,value} in the matchLabels map is equivalent to an element of matchExpressions, whose key field is "key", the operator is "In", and the values array contains only "value". The requirements are ANDed.™
≤
string≤
object˙"
x-kubernetes-map-type	atomic


=io.k8s.apimachinery.pkg.apis.meta.v1.LabelSelectorRequirementÆ"xA label selector requirement is a selector that contains values, a key, and an operator that relates the key and values.ökeyöoperator≤
object î
F
key?"2key is the label key that the selector applies to.≤
string
é
operatorÅ"toperator represents a key's relationship to a set of values. Valid operators are In, NotIn, Exists and DoesNotExist.≤
string
∏
values≠"Ívalues is an array of string values. If the operator is In or NotIn, the values array must be non-empty. If the operator is Exists or DoesNotExist, the values array must be empty. This array is replaced during a strategic merge patch.≤
array∫
≤
string˙#
x-kubernetes-list-type	atomic

¥
-io.k8s.apimachinery.pkg.apis.meta.v1.ListMetaÇ"£ListMeta describes metadata that synthetic resources must have, including lists and various status objects. A resource may have only one of {ObjectMeta, ListMeta}.≤
object Õ
‰
continue◊"…continue may be set if the user set a limit on the number of items returned, and indicates that the server has more data available. The value is opaque and may be used to issue another request to the endpoint that served this list to retrieve the next set of available objects. Continuing a consistent list may not be possible if the server configuration has changed or more than a few minutes have passed. The resourceVersion field returned when using this continue value will be identical to the value in the first response, unless you have received this token from an error message.≤
string
ﬂ
remainingItemCount»int64"≤remainingItemCount is the number of subsequent items in the list which are not included in this list response. If the list request contained label or field selectors, then the number of remaining items is unknown and the field will be left unset and omitted during serialization. If the list is complete (either because it is not chunking or because this is the last chunk), then there are no more remaining items and this field will be left unset and omitted during serialization. Servers older than v1.15 do not set this field. The intended use of the remainingItemCount is *estimating* the size of a collection. Clients should not rely on the remainingItemCount to be set or to be exact.≤	
integer
•
resourceVersionë"ÉString that identifies the server's internal version of this object that can be used by clients to determine when objects have changed. Value must be treated as opaque by clients and passed unmodified back to the server. Populated by the system. Read-only. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#concurrency-control-and-consistency≤
string
t
selfLinkh"[Deprecated: selfLink is a legacy read-only field that is no longer populated by the system.≤
string
„
	shardInfo’
<#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ShardInfo"îshardInfo is set when the list is a filtered subset of the full collection, as selected by a shard selector on the request. It echoes back the selector so clients can verify which shard they received and merge sharded responses. Clients should not cache sharded list responses as a full representation of the collection.

This is an alpha field and requires enabling the ShardedListAndWatch feature gate.
ë
7io.k8s.apimachinery.pkg.apis.meta.v1.ManagedFieldsEntry’"sManagedFieldsEntry is a workflow-id, a FieldSet and the group version of the resource that the fieldset applies to.≤
object —
ñ

apiVersioná"˘APIVersion defines the version of this resource that this field set applies to. The format is "group/version" just like the top-level APIVersion field. It is necessary to track the version of a field set because it cannot be automatically converted.≤
string
†

fieldsTypeë"ÉFieldsType is the discriminator for the different fields format and version. There is currently only one possible value: "FieldsV1"≤
string
ù
fieldsV1ê
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.FieldsV1"QFieldsV1 holds the first JSON version format as described in the "FieldsV1" type.
W
managerL"?Manager is an identifier of the workflow managing these fields.≤
string
≤
	operation§"ñOperation is the type of operation which lead to this ManagedFieldsEntry being created. The only valid values for this field are 'Apply' and 'Update'.≤
string
Û
subresource„"’Subresource is the name of the subresource used to update that object, or empty string if the object was updated through the main resource. The value of this field is used to distinguish between managers, even if they share the same name. For example, a status update will be distinct from a regular update using the same manager name. Note that the APIVersion field is not related to the Subresource field and it always corresponds to the version of the main resource.≤
string
Ó
timeÂ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"©Time is the timestamp of when the ManagedFields entry was added. The timestamp will also be updated if a field is added, the manager changes any of the owned fields value or removes a field. The timestamp does not update when a field is removed from the entry because another manager took it over.
à
.io.k8s.apimachinery.pkg.apis.meta.v1.MicroTimeV	date-time">MicroTime is version of Time with microsecond level precision.≤
string
ª>
/io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMetaá>"lObjectMeta is metadata that all persisted resources must have, which includes all objects users must create.≤
object ä=
›
annotationsÕ"ØAnnotations is an unstructured key value map stored with a resource that may be set by external tools to store and retrieve arbitrary metadata. They are not queryable and should be preserved when modifying objects. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/annotations™
≤
string≤
object
Ó
creationTimestampÿ
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"úCreationTimestamp is a timestamp representing the server time when this object was created. It is not guaranteed to be set in happens-before order across separate operations. Clients may not set this value. It is represented in RFC3339 form and is in UTC.

Populated by the system. Read-only. Null for lists. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata

deletionGracePeriodSeconds—int64"ªNumber of seconds allowed for this object to gracefully terminate before it will be removed from the system. Only set when deletionTimestamp is also set. May only be shortened. Read-only.≤	
integer
§
deletionTimestampé
7#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Time"“
DeletionTimestamp is RFC 3339 date and time at which this resource will be deleted. This field is set by the server when a graceful deletion is requested by the user, and is not directly settable by a client. The resource is expected to be deleted (no longer visible from resource lists, and not reachable by name) after the time in this field, once the finalizers list is empty. As long as the finalizers list contains items, deletion is blocked. Once the deletionTimestamp is set, this value may not be unset or be set further into the future, although it may be shortened or the resource may be deleted prior to this time. For example, a user may request that a pod is deleted in 30 seconds. The Kubelet will react by sending a graceful termination signal to the containers in the pod. After that 30 seconds, the Kubelet will send a hard termination signal (SIGKILL) to the container and after cleanup, remove the pod from the API. In the presence of network partitions, this object may still exist after this timestamp, until an administrator or automated process can determine the resource is fully terminated. If not set, graceful deletion of the object has not been requested.

Populated by the system when a graceful deletion is requested. Read-only. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#metadata
Å

finalizersÚ"àMust be empty before the object is deleted from the registry. Each entry is an identifier for the responsible component that will remove the entry from the list. If the deletionTimestamp of the object is non-nil, entries in this list can only be removed. Finalizers may be processed and removed in any order.  Order is NOT enforced because it introduces significant risk of stuck finalizers. finalizers is a shared field, any actor with permission can reorder it. If the finalizer list is processed in order, then this can lead to a situation in which the component responsible for the first finalizer in the list is waiting for a signal (field value, external system, or other) produced by a component responsible for a finalizer later in the list, resulting in a deadlock. Without enforced ordering finalizers are free to order amongst themselves and are not vulnerable to ordering changes in the list.≤
array∫
≤
string˙ 
x-kubernetes-list-typeset
˙'
x-kubernetes-patch-strategymerge

∆
generateNameµ"ßGenerateName is an optional prefix, used by the server, to generate a unique name ONLY IF the Name field has not been provided. If this field is used, the name returned to the client will be different than the name passed. This value will also be combined with a unique suffix. The provided value has the same validation rules as the Name field, and may be truncated by the length of the suffix required to make the value unique on the server.

If this field is specified and the generated name exists, the server will return a 409.

Applied only if Name is not specified. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#idempotency≤
string
í

generationÉint64"nA sequence number representing a specific generation of the desired state. Populated by the system. Read-only.≤	
integer
ü
labelsî"ˆMap of string keys and values that can be used to organize and categorize (scope and select) objects. May match selectors of replication controllers and services. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/labels™
≤
string≤
object
©
managedFieldsó"òManagedFields maps workflow-id and version to the set of fields that are managed by that workflow. This is mostly for internal housekeeping, and users typically shouldn't need to set or understand this field. A workflow can be the user's name, a controller's name, or the name of a specific apply path like "ci-cd". The set of fields is always in the version that the workflow used when modifying the object.≤
array∫I
G
E#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ManagedFieldsEntry˙#
x-kubernetes-list-type	atomic

å
nameÉ"ıName must be unique within a namespace. Is required when creating resources, although some resources may allow a client to request the generation of an appropriate name automatically. Name is primarily intended for creation idempotence and configuration definition. Cannot be updated. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names#names≤
string
ø
	namespace±"£Namespace defines the space within which each name must be unique. An empty namespace is equivalent to the "default" namespace, but "default" is the canonical representation. Not all objects are required to be scoped to a namespace - the value of this field for those objects will be empty.

Must be a DNS_LABEL. Cannot be updated. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/namespaces≤
string
ƒ
ownerReferences∞"ºList of objects depended by this object. If ALL objects in the list have been deleted, this object will be garbage collected. If this object is managed by a controller, then an entry in this list will point to this controller, with the controller field set to true. There cannot be more than one managing controller.≤
array∫E
C
A#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.OwnerReference˙&
x-kubernetes-list-map-keys- uid
˙ 
x-kubernetes-list-typemap
˙&
x-kubernetes-patch-merge-keyuid
˙'
x-kubernetes-patch-strategymerge

ë
resourceVersion˝"ÔAn opaque value that represents the internal version of this object that can be used by clients to determine when objects have changed. May be used for optimistic concurrency, change detection, and the watch operation on a resource or set of resources. Clients must treat these values as opaque and passed unmodified back to the server. They may only be valid for a particular resource or set of resources.

Populated by the system. Read-only. Value must be treated as opaque by clients and . More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#concurrency-control-and-consistency≤
string
t
selfLinkh"[Deprecated: selfLink is a legacy read-only field that is no longer populated by the system.≤
string
 
uid¬"¥UID is the unique in time and space value for this object. It is typically generated by the server on successful creation of a resource and is not allowed to change on PUT operations.

Populated by the system. Read-only. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names#uids≤
string
ó
3io.k8s.apimachinery.pkg.apis.meta.v1.OwnerReferenceﬂ
"«OwnerReference contains enough information to let you identify an owning object. An owning object must be in the same namespace as the dependent, or be cluster-scoped, so there is no namespace field.ö
apiVersionökindönameöuid≤
object ¿
7

apiVersion)"API version of the referent.≤
string
â
blockOwnerDeletionÚ"„If true, AND if the owner has the "foregroundDeletion" finalizer, then the owner cannot be deleted from the key-value store until this reference is removed. See https://kubernetes.io/docs/concepts/architecture/garbage-collection/#foreground-deletion for how the garbage collector interacts with this field and enforces the foreground deletion. Defaults to false. To set this field, a user needs "delete" permission of the owner, otherwise 422 (Unprocessable Entity) will be returned.≤	
boolean
V

controllerH":If true, this reference points to the managing controller.≤	
boolean
ó
kindé"ÄKind of the referent. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
É
name{"nName of the referent. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names#names≤
string
Ä
uidy"lUID of the referent. More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names#uids≤
string˙"
x-kubernetes-map-type	atomic

ì
*io.k8s.apimachinery.pkg.apis.meta.v1.Patche"XPatch is provided to give a concrete name and type to the Kubernetes PATCH request body.≤
object
ñ
2io.k8s.apimachinery.pkg.apis.meta.v1.Preconditionsﬂ"ZPreconditions must be fulfilled before an operation (update, delete, etc.) is carried out.≤
object u
D
resourceVersion1"$Specifies the target ResourceVersion≤
string
-
uid&"Specifies the target UID.≤
string
•
>io.k8s.apimachinery.pkg.apis.meta.v1.ServerAddressByClientCIDR‚"çServerAddressByClientCIDR helps the client to determine the server address that they should use, depending on the clientCIDR that they match.ö
clientCIDRöserverAddress≤
object ¶
Ä

clientCIDRr"eThe CIDR with which clients can match their IP to figure out the server address that they should use.≤
string
†
serverAddressé"ÄAddress of this server, suitable for a client that matches the above CIDR. This can be a hostname, hostname:port, IP or IP:port.≤
string
ß
.io.k8s.apimachinery.pkg.apis.meta.v1.ShardInfoÙ"úShardInfo describes the shard selector that was applied to produce a list response. Its presence on a list response indicates the list is a filtered subset.öselector≤
object ª
∏
selector´"ùselector is the shard selector string from the request, echoed back so clients can verify which shard they received and merge responses from multiple shards.≤
string
¨
+io.k8s.apimachinery.pkg.apis.meta.v1.Status¸"CStatus is a return value for calls that don't return other objects.≤
object ◊
æ

apiVersionØ"°APIVersion defines the versioned schema of this representation of an object. Servers should convert recognized schemas to the latest internal value, and may reject unrecognized values. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#resources≤
string
V
codeNint32"9Suggested HTTP return code for this status, 0 if not set.≤	
integer
¨
details†
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.StatusDetails"€Extended data associated with the reason.  Each reason may define its own extended details. This field is optional and the data returned is not guaranteed to conform to any schema except that defined by the reason type.
π
kind∞"¢Kind is a string value representing the REST resource this object represents. Servers may infer this from the endpoint the client submits requests to. Cannot be updated. In CamelCase. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
U
messageJ"=A human-readable description of the status of this operation.≤
string
œ
metadata¬
;#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.ListMeta"ÇStandard list metadata. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds
‰
reasonŸ"ÀA machine-readable description of why this operation is in the "Failure" status. If this value is empty there is no information available. A Reason clarifies an HTTP status code but does not override it.≤
string
¿
statusµ"ßStatus of the operation. One of: "Success" or "Failure". More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#spec-and-status≤
string˙N
x-kubernetes-group-version-kind+)- group: ""
  kind: Status
  version: v1

Ü
0io.k8s.apimachinery.pkg.apis.meta.v1.StatusCause—"xStatusCause provides more information about an api.Status failure, including cases when multiple errors are encountered.≤
object »
∂
field¨"ûThe field of the resource that has caused this error, as named by its JSON serialization. May include dot and postfix notation for nested attributes. Arrays are zero-indexed.  Fields may appear more than once in an array of causes due to fields having multiple errors. Optional.

Examples:
  "name" - the field "name" on the current resource
  "items[0].name" - the field "name" on the first array entry in "items"≤
string

messaget"gA human-readable description of the cause of the error.  This field may be presented as-is to a reader.≤
string
ã
reasonÄ"sA machine-readable description of the cause of the error. If this value is empty there is no information available.≤
string
¢
2io.k8s.apimachinery.pkg.apis.meta.v1.StatusDetailsÎ"ÈStatusDetails is a set of additional properties that MAY be set by the server to provide additional information about a response. The Reason field of a Status object defines what attributes will be set. Clients must ignore fields that do not match the defined type of each attribute, and should assume that any attribute may be empty, invalid, or under defined.≤
object 	
Ü
causes˚"ÉThe Causes array includes more details associated with the StatusReason failure. Not all StatusReasons may provide detailed causes.≤
array∫B
@
>#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.StatusCause˙#
x-kubernetes-list-type	atomic

b
groupY"LThe group attribute of the resource associated with the status StatusReason.≤
string
ç
kindÑ"ˆThe kind attribute of the resource associated with the status StatusReason. On some operations may differ from the requested resource Kind. More info: https://git.k8s.io/community/contributors/devel/sig-architecture/api-conventions.md#types-kinds≤
string
ó
nameé"ÄThe name attribute of the resource associated with the status StatusReason (when there is a single name which can be described).≤
string
ó
retryAfterSecondsÅint32"ÎIf specified, the time in seconds before the operation should be retried. Some errors may indicate the client must take an alternate action - for those errors this field may indicate how long to wait before taking the alternate action.≤	
integer
º
uid¥"¶UID of the resource. (when there is a single resource which can be described). More info: https://kubernetes.io/docs/concepts/overview/working-with-objects/names#uids≤
string
Ú
)io.k8s.apimachinery.pkg.apis.meta.v1.Timeƒ	date-time"´Time is a wrapper around time.Time which supports correct marshaling to YAML and JSON.  Wrappers are provided for many of the factory methods that the time package offers.≤
string
‡"
/io.k8s.apimachinery.pkg.apis.meta.v1.WatchEvent¨""6Event represents a single event to a watched resource.ötypeöobject≤
object ◊
ø
object¥
:#/definitions/io.k8s.apimachinery.pkg.runtime.RawExtension"ıObject is:
 * If Type is Added or Modified: the new state of the object.
 * If Type is Deleted: the state of the object immediately before deletion.
 * If Type is Error: *Status is recommended; other types may make sense
   depending on context.

type≤
string˙˙
x-kubernetes-group-version-kind÷”- group: ""
  kind: WatchEvent
  version: v1
- group: admission.k8s.io
  kind: WatchEvent
  version: v1
- group: admission.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: admissionregistration.k8s.io
  kind: WatchEvent
  version: v1
- group: admissionregistration.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: admissionregistration.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: apiextensions.k8s.io
  kind: WatchEvent
  version: v1
- group: apiextensions.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: apiregistration.k8s.io
  kind: WatchEvent
  version: v1
- group: apiregistration.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: apps
  kind: WatchEvent
  version: v1
- group: apps
  kind: WatchEvent
  version: v1beta1
- group: apps
  kind: WatchEvent
  version: v1beta2
- group: authentication.k8s.io
  kind: WatchEvent
  version: v1
- group: authentication.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: authentication.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: authorization.k8s.io
  kind: WatchEvent
  version: v1
- group: authorization.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: autoscaling
  kind: WatchEvent
  version: v1
- group: autoscaling
  kind: WatchEvent
  version: v2
- group: batch
  kind: WatchEvent
  version: v1
- group: batch
  kind: WatchEvent
  version: v1beta1
- group: certificates.k8s.io
  kind: WatchEvent
  version: v1
- group: certificates.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: certificates.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: coordination.k8s.io
  kind: WatchEvent
  version: v1
- group: coordination.k8s.io
  kind: WatchEvent
  version: v1alpha2
- group: coordination.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: discovery.k8s.io
  kind: WatchEvent
  version: v1
- group: discovery.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: events.k8s.io
  kind: WatchEvent
  version: v1
- group: events.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: extensions
  kind: WatchEvent
  version: v1beta1
- group: flowcontrol.apiserver.k8s.io
  kind: WatchEvent
  version: v1
- group: flowcontrol.apiserver.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: flowcontrol.apiserver.k8s.io
  kind: WatchEvent
  version: v1beta2
- group: flowcontrol.apiserver.k8s.io
  kind: WatchEvent
  version: v1beta3
- group: imagepolicy.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: internal.apiserver.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: lifecycle.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: networking.k8s.io
  kind: WatchEvent
  version: v1
- group: networking.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: node.k8s.io
  kind: WatchEvent
  version: v1
- group: node.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: node.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: policy
  kind: WatchEvent
  version: v1
- group: policy
  kind: WatchEvent
  version: v1beta1
- group: rbac.authorization.k8s.io
  kind: WatchEvent
  version: v1
- group: rbac.authorization.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: rbac.authorization.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: resource.k8s.io
  kind: WatchEvent
  version: v1
- group: resource.k8s.io
  kind: WatchEvent
  version: v1alpha3
- group: resource.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: resource.k8s.io
  kind: WatchEvent
  version: v1beta2
- group: scheduling.k8s.io
  kind: WatchEvent
  version: v1
- group: scheduling.k8s.io
  kind: WatchEvent
  version: v1alpha3
- group: scheduling.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: storage.k8s.io
  kind: WatchEvent
  version: v1
- group: storage.k8s.io
  kind: WatchEvent
  version: v1alpha1
- group: storage.k8s.io
  kind: WatchEvent
  version: v1beta1
- group: storagemigration.k8s.io
  kind: WatchEvent
  version: v1
- group: storagemigration.k8s.io
  kind: WatchEvent
  version: v1beta1

Ö
,io.k8s.apimachinery.pkg.runtime.RawExtension‘
"∆
RawExtension is used to hold extensions in external versions.

To use this, make a field which has RawExtension as its type in your external, versioned struct, and Object in your internal struct. You also need to register your various plugin types.

// Internal package:

	type MyAPIObject struct {
		runtime.TypeMeta `json:""`
		MyPlugin runtime.Object `json:"myPlugin"`
	}

	type PluginA struct {
		AOption string `json:"aOption"`
	}

// External package:

	type MyAPIObject struct {
		runtime.TypeMeta `json:""`
		MyPlugin runtime.RawExtension `json:"myPlugin"`
	}

	type PluginA struct {
		AOption string `json:"aOption"`
	}

// On the wire, the JSON will look something like this:

	{
		"kind":"MyAPIObject",
		"apiVersion":"v1",
		"myPlugin": {
			"kind":"PluginA",
			"aOption":"foo",
		},
	}

So what happens? Decode first uses json or yaml to unmarshal the serialized data into your external MyAPIObject. That causes the raw JSON to be stored, but not unpacked. The next step is to copy (using pkg/conversion) into the internal struct. The runtime package's DefaultScheme has conversion functions installed which will unpack the JSON stored in RawExtension, turning it into the correct object type, and storing it in the Object. (TODO: In the case where the object is of an unknown type, a runtime.Unknown object will be created and stored.)≤
object
¬
/io.k8s.apimachinery.pkg.util.intstr.IntOrStringéint-or-string"ÒIntOrString is a type that can hold an int32 or a string.  When used in JSON or YAML marshalling and unmarshalling, it produces or consumes the inner type.  This allows you to have, for example, a JSON field that can accept a name or number.≤
stringRüz
…
allowWatchBookmarks-HC2hJt-J®•¢query˜allowWatchBookmarks requests watch events with type "BOOKMARK". Servers that do not implement bookmarks may ignore this flag and bookmarks are sent at the server's discretion. Clients should not assume bookmarks are returned at any specific interval, nor may they assume the server will send any BOOKMARK event during a session. If this is not a watch, this field is ignored."allowWatchBookmarks2boolean†
c
body-2Y1dVQaQR
Pbodybody*B
@#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.DeleteOptions
]
body-78PwaGsrL
Jbodybody *:
8#/definitions/io.k8s.apimachinery.pkg.apis.meta.v1.Patch
á
command-Py3eQybpsqoqueryRCommand is the remote command to execute. argv array. Not executed within a shell."command2string†
§
container-1GeXxFDCçäáqueryhThe container for which to stream logs. Defaults to only container if there is one container in the pod."	container2string†
∞
container-_Q-EJ3nRôñìquerytThe container in which to execute the command. Defaults to only container if there is only one container in the pod."	container2string†
¨
container-i5dOmRiMïíèquerypContainer in which to execute the command. Defaults to only container if there is only one container in the pod."	container2string†
Ç

continue-QfD61s0iÏ	È	Ê	query«	The continue option should be set when retrieving more results from the server. Since this value is server defined, clients may only use the continue value from a previous query result with identical query parameters (except for the value of continue) and the server may reject a continue value it does not recognize. If the specified continue value is no longer valid whether due to expiration (generally five to fifteen minutes) or a configuration change on the server, the server will respond with a 410 ResourceExpired error together with a continue token. If the client needs a consistent list, it must restart their list without the continue field. Otherwise, the client may send another list request with the token received with the 410 error, the server will respond with a list starting from the next key, but from the latest snapshot, which is inconsistent from the previous list results - objects that are created, modified, or deleted after the first list request will be included in the response, as long as their keys are after the "next key".

This field is not supported when watch is true. Clients may start a watch from the last resourceVersion value returned by the server and not miss any modifications."continue2string†
∆
fieldManager-7c6nTn1T¨©¶queryÉfieldManager is a name associated with the actor or entity that is making these changes. The value must be less than or 128 characters long, and only contain printable characters, as defined by https://golang.org/pkg/unicode/#IsPrint. This field is required for apply requests (application/apply-patch) but optional for non-apply patch types (JsonPatch, MergePatch, StrategicMergePatch)."fieldManager2string†
≠
fieldManager-Qy4HdaTWìêçqueryÍfieldManager is a name associated with the actor or entity that is making these changes. The value must be less than or 128 characters long, and only contain printable characters, as defined by https://golang.org/pkg/unicode/#IsPrint."fieldManager2string†
ü
fieldSelector-xIcQKXFGÑÅquery\A selector to restrict the list of returned objects by their fields. Defaults to everything."fieldSelector2string†
h
follow-9OIXh_2RUSQquery4Follow the log stream of the pod. Defaults to false."follow2boolean†
ﬁ
force-tOGGb0YiÀ»≈query®Force is going to "force" Apply requests. It means user will re-acquire conflicting fields owned by other people. Force flag must be unset for non-apply patch requests."force2boolean†
Å
gracePeriodSeconds--K5HaBOS·ﬁ€query±The duration in seconds before the object should be deleted. Value must be non-negative integer. The value zero indicates delete immediately. If this value is nil, the default grace period for the specified type will be used. Defaults to a per object value if not specified. zero means delete immediately."gracePeriodSeconds2integer†
‰
9ignoreStoreReadErrorWithClusterBreakingPotential-QbNkfIqj¶£†queryÿif set to true, it will trigger an unsafe deletion of the resource in case the normal deletion flow fails with a corrupt object error. A resource is considered corrupt if it can not be retrieved from the underlying storage successfully because of a) its data can not be transformed e.g. decryption failure, or b) it fails to decode into an object. NOTE: unsafe deletion ignores finalizer constraints, skips precondition checks, and removes the object from the storage. WARNING: This may potentially break the cluster if the workload associated with the resource being unsafe-deleted relies on normal deletion flow. Use only if you REALLY know what you are doing. The default value is false, and the user must opt in to enable it"0ignoreStoreReadErrorWithClusterBreakingPotential2boolean†
≥
%insecureSkipTLSVerifyBackend-gM00jVbeâÜÉqueryœinsecureSkipTLSVerifyBackend indicates that the apiserver should not confirm the validity of the serving certificate of the backend it is connecting to.  This will make the HTTPS connection between the apiserver and the backend insecure. This means the apiserver cannot verify the log data it is receiving came from the real kubelet.  If the kubelet is configured to verify the apiserver's TLS credentials, it does not mean the connection to the real kubelet is vulnerable to a man in the middle attack (e.g. an attacker could not intercept the actual log data coming from the real kubelet)."insecureSkipTLSVerifyBackend2boolean†
ü
labelSelector-5Zw57w4CÑÅquery\A selector to restrict the list of returned objects by their labels. Defaults to everything."labelSelector2string†
ä
limit-1NfNmdNH˜
Ù
Ò
query‘
limit is a maximum number of responses to return for a list call. If more items exist, the server will set the `continue` field on the list metadata to a value that can be used with the same initial query to retrieve the next set of results. Setting a limit may return fewer than the requested amount of items (up to zero items) in the event all requested objects are filtered out and clients should only use the presence of the continue field to determine whether more results are available. Servers may choose not to support the limit argument and will return all of the available results. If limit is specified and the continue field is empty, clients may assume that no more results are available. This field is not supported if watch is true.

The server guarantees that the objects returned when using continue will be identical to issuing a single list call without a limit - that is, no objects created, modified, or deleted after the first request is issued will be included in any subsequent continued requests. This is sometimes referred to as a consistent snapshot, and ensures that a client that is using limit to receive smaller chunks of a very large result can ensure they see all possible objects. If objects are updated during a chunked list the version of the object that was present at the time the first list result was calculated is returned."limit2integer†
ï
limitBytes-zwd1RXuc˝˙˜query’If set, the number of bytes to read from the server before terminating the log output. This may not display a complete final line of logging, and may return slightly more or slightly less than the specified limit."
limitBytes2integer†
t
namespace-vgWSWtn3^\"Zpath:object name and auth scope, such as for teams and projects"	namespace*stringò
Ï
orphanDependents-uRB25kX5ŒÀ»query†Deprecated: please use the PropagationPolicy, this field will be deprecated in 1.7. Should the dependent objects be orphaned. If true/false, the "orphan" finalizer will be added to/removed from the object's finalizers list. Either this field or PropagationPolicy may be set, but not both."orphanDependents2boolean†
i
ports-91KROJmmWUSquery7List of ports to forward Required when using WebSockets"ports2integer†
Õ
pretty-tJGM1-ngπ∂≥queryñIf 'true', then the output is pretty printed. Defaults to 'false' unless the user-agent indicates a browser or command-line HTTP tool (curl and wget)."pretty2string†
u
previous-1jxDPu3y`^\query=Return previous terminated container logs. Defaults to false."previous2boolean†
§
propagationPolicy-6jk3prlOÖÇˇquery◊Whether and how garbage collection will be performed. Either this field or OrphanDependents may be set, but not both. The default policy is decided by the existing finalizer set in the metadata.finalizers and the resource-specific default policy. Acceptable values are: 'Orphan' - orphan the dependents; 'Background' - allow the garbage collector to delete the dependents in the background; 'Foreground' - a cascading policy that deletes all dependents in the foreground."propagationPolicy2string†
ï
resourceVersion-5WAnf1kx¯ıÚqueryÃresourceVersion sets a constraint on what resource versions a request may be served from. See https://kubernetes.io/docs/reference/using-api/api-concepts/#resource-versions for details.

Defaults to unset"resourceVersion2string†
˘
resourceVersionMatch-t8XhRHeC◊‘—query¶resourceVersionMatch determines how resourceVersion is applied to list calls. It is highly recommended that resourceVersionMatch be set for list calls where resourceVersion is set See https://kubernetes.io/docs/reference/using-api/api-concepts/#resource-versions for details.

Defaults to unset"resourceVersionMatch2string†
≤
sendInitialEvents-rLXlEK_kìêçquery‰
`sendInitialEvents=true` may be set together with `watch=true`. In that case, the watch stream will begin with synthetic events to produce the current state of objects in the collection. Once all such events have been sent, a synthetic "Bookmark" event  will be sent. The bookmark will report the ResourceVersion (RV) corresponding to the set of objects, and be marked with `"k8s.io/initial-events-end": "true"` annotation. Afterwards, the watch stream will proceed as usual, sending watch events corresponding to changes (subsequent to the RV) to objects watched.

When `sendInitialEvents` option is set, we require `resourceVersionMatch` option to also be set. The semantic of the watch request is as following: - `resourceVersionMatch` = NotOlderThan
  is interpreted as "data at least as new as the provided `resourceVersion`"
  and the bookmark event is send when the state is synced
  to a `resourceVersion` at least as fresh as the one provided by the ListOptions.
  If `resourceVersion` is unset, this is interpreted as "consistent read" and the
  bookmark event is send when the state is synced at least to the moment
  when request started being processed.
- `resourceVersionMatch` set to any other value or unset
  Invalid error is returned.

Defaults to true if `resourceVersion=""` or `resourceVersion="0"` (for backward compatibility reasons) and to false otherwise."sendInitialEvents2boolean†
Õ
shardSelector-Kgyki_3_≤Ø¨queryàshardSelector restricts the list of returned objects using a CEL-based shard selector expression. The format uses the shardRange() function combined with || (logical OR) to specify one or more hash ranges:

  shardRange(object.metadata.uid, '0x0', '0x8000000000000000')
  shardRange(object.metadata.uid, '0x0', '0x8000000000000000') || shardRange(object.metadata.uid, '0x8000000000000000', '0x10000000000000000')

Field paths use CEL-style object-rooted syntax (e.g. "object.metadata.uid"), NOT the fieldSelector format ("metadata.uid"). Currently supported paths:
  - object.metadata.uid
  - object.metadata.namespace

hexStart and hexEnd are single-quoted CEL string literals with a '0x' prefix, defining the inclusive lower and exclusive upper bounds over the 64-bit FNV-1a hash space. The full range is [0x0, 0x10000000000000000), where the exclusive upper bound equals 2^64.

Examples:
  2-shard split:
    shard 0: shardRange(object.metadata.uid, '0x0000000000000000', '0x8000000000000000')
    shard 1: shardRange(object.metadata.uid, '0x8000000000000000', '0x10000000000000000')
  4-shard split:
    shard 0: shardRange(object.metadata.uid, '0x0000000000000000', '0x4000000000000000')
    shard 1: shardRange(object.metadata.uid, '0x4000000000000000', '0x8000000000000000')
    shard 2: shardRange(object.metadata.uid, '0x8000000000000000', '0xc000000000000000')
    shard 3: shardRange(object.metadata.uid, '0xc000000000000000', '0x10000000000000000')

This is an alpha field and requires enabling the ShardedListAndWatch feature gate."shardSelector2string†
‰
sinceSeconds-vE2NLdnP «ƒquery†A relative time in seconds before the current time from which to show logs. If this value precedes the time a pod was started, only logs since the pod start will be returned. If this value is in the future, no logs will be returned. Only one of sinceSeconds or sinceTime may be specified."sinceSeconds2integer†
î
stderr-26jJhFURÄ~|query_Stderr if true indicates that stderr is to be redirected for the attach call. Defaults to true."stderr2boolean†
p
stderr-W_1TNlWc][Yquery<Redirect the standard error stream of the pod for this call."stderr2boolean†
Å
stdin-PSzNhyUComkqueryORedirect the standard input stream of the pod for this call. Defaults to false."stdin2boolean†
ë
stdin-sEFnN3IS}{query_Stdin if true, redirects the standard input stream of the pod for this call. Defaults to false."stdin2boolean†
q
stdout--EZLRwV1^\Zquery=Redirect the standard output stream of the pod for this call."stdout2boolean†
î
stdout-005YMKE6Ä~|query_Stdout if true indicates that stdout is to be redirected for the attach call. Defaults to true."stdout2boolean†
œ
stream-l-48cgXvª∏µqueryòSpecify which container log stream to return to the client. Acceptable values are "All", "Stdout" and "Stderr". If not specified, "All" is used, and both stdout and stderr are returned interleaved. Note that when "TailLines" is specified, "Stream" can only be set to nil or "All"."stream2string†
∞
tailLines-9xQLWHMVôñìqueryÚIf set, the number of lines from the end of the logs to show. If not specified, logs are shown from the creation of the container or sinceSeconds or sinceTime. Note that when "TailLines" is specified, "Stream" can only be set to nil or "All"."	tailLines2integer†
∑
timeoutSeconds-yvYezaOCõòïquerypTimeout for the list/watch call. This limits the duration of the call, regardless of any activity or inactivity."timeoutSeconds2integer†
∞
timestamps-c17fW1w_òïíqueryqIf true, add an RFC3339 or RFC3339Nano timestamp at the beginning of every line of log output. Defaults to false."
timestamps2boolean†
˛
tty-g7MlET_lÌÍÁqueryÃTTY if true indicates that a tty will be allocated for the attach call. This is passed through the container runtime so the tty is allocated on the worker node by the container runtime. Defaults to false."tty2boolean†
Ü
tty-s0flW37OvtrqueryXTTY if true indicates that a tty will be allocated for the exec call. Defaults to false."tty2boolean†
¡
watch-XNNPZGbKÆ´®queryãWatch for changes to the described resources and return them as a stream of add, update, and remove notifications. Specify resourceVersion."watch2boolean†b

BearerToken jO
M
BearerToken><
apiKeyauthorizationheader"Bearer Token authentication