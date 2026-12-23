//! The answers the game offers to nobody but the Dark Urge, held back unless a scene or the walkthrough wishes for one.
//!
//! They stand among the others with nothing to tell them by (a sorcerer's says "[SORCERER]", the Urge's says nothing), many of them first, where the bot answers with the
//! first civil one: played through the choices of all the game's dialogues that hold one (394, 2026-12-23), it would have taken the Urge's in 155 ("Imagine hacking the
//! grabby paw off"). Karlach thinks less of a host who does, and the way to her night, and to a father refused, goes by the others.
//!
//! What they say is kept as numbers (FNV-1a of the letters and digits, in lower case), read out of the game's dialogues: every answer asked for by the tag
//! `REALLY_DARK_URGE` whose words are nowhere offered to anybody else.

use super::answers::civil;
use super::Answer;

/// The answers, each as the number its words make, in order.
#[rustfmt::skip]
const ONLY_THE_URGE_S: [u64; 655] = [
    0x006c4442b73e9d04, 0x00f960de5fedf2fb, 0x01f0264eb718a938, 0x02f3a378890d3794, 0x030c36066f2f9f28, 0x033299067cfa1d69, 0x03c2a94aaf24aed4, 0x0412ad00a2e89f49, 0x044162f4a9638778,
    0x0479f26e3a1e21e4, 0x04af0c5f70fab32a, 0x04c0741841d15ed4, 0x04c8dc74f9663565, 0x04c9a7fdb2b52e39, 0x04e5204ad2a05d2f, 0x04ede2d5545ebecd, 0x056a11489bd2d558, 0x0589ec24460d40d9,
    0x0599d608243de118, 0x05ab2f7dbe13526c, 0x05c4be3e7bb7745d, 0x061d915f5830257b, 0x066e5170bc8cdaa7, 0x068e5ae1eba47259, 0x075b6cd443ea44e7, 0x086921066fa223d7, 0x09854e18bf9c28b0,
    0x0a83f2fa82882ba7, 0x0a918bcb2b54a6b0, 0x0b66e14b6b17b939, 0x0c33b5864ff14c5d, 0x0d5c3bd035c15e83, 0x0e62272bc7bccaf7, 0x0e78afe706f6e697, 0x0f623403155e33f2, 0x0fbcafc1ec6ac86c,
    0x10041622b80c5e8c, 0x103b407082473a01, 0x1048e6eab26e4936, 0x10f2a6eaa469e708, 0x112149c3c3adc18b, 0x11be2f683d11861d, 0x11d69d3a71b7dff6, 0x12b8dea6ce759665, 0x12d2ddc70ffe35be,
    0x132123a403864cdb, 0x13de34dec58ff857, 0x14813c62496994c2, 0x155f5ad09c403482, 0x156f53ce98538184, 0x157c69d7a3e82d12, 0x15e3ac0913967e1b, 0x16039dc1300983d7, 0x162873cbd4b7aebb,
    0x1695a0eafedcad97, 0x1698008842881de9, 0x16a32e151133bb79, 0x16b89cfd25ce61a1, 0x183659b9fc4d2b65, 0x1a4f9ee5d070b6ed, 0x1a7a846326635293, 0x1a7d454cc2bf6496, 0x1a95a324cdbdd119,
    0x1ab343a4f08fb156, 0x1ba1a3581c1f9228, 0x1bc4e8faa01cdf0c, 0x1be12e1295cd68f2, 0x1c2c33432ce2d56b, 0x1c4f247bf2d57fdb, 0x1c76f9b8cfc479f1, 0x1df8f2655c6fd82e, 0x1e48041d17b130dc,
    0x1e6da83fb4f7c106, 0x1f615bc34a4a1ba7, 0x202834533b2227fc, 0x2047e1eaeaa779b4, 0x209f782fe53e9519, 0x20f9b7d89b34a99c, 0x21128082a096d2c9, 0x21d1db5dbfc319c6, 0x21e6bdb03deaede0,
    0x22b32587eb01cdc6, 0x22cc6ee755e93404, 0x2311fbf22f77325b, 0x235043cd835e3717, 0x235c64ca9a6f2e5b, 0x2375550770b20fc1, 0x2391ccf1a900f7fd, 0x23ea1765a14a0042, 0x241df668536f459c,
    0x2427e92dbe39fc57, 0x247b08a2eab498fc, 0x24b96a7dcf648b5e, 0x24be169938fc9d60, 0x25697c06999cc23b, 0x25c07880325c70d3, 0x26884671fc3ada6e, 0x27856044b043641d, 0x2842937b31e2dc8a,
    0x28ba0a1b83bd83fb, 0x28c5ed0347d53772, 0x2925fda09b37a42b, 0x2a070149150d010a, 0x2a4f6c472fa46e21, 0x2a5cb988b392ac5c, 0x2a5d9de5b7d923c9, 0x2a90a2a52c4c766b, 0x2aa35f61915c498a,
    0x2b29d95e8a268fc3, 0x2b3a6a6fe80c89b1, 0x2b45c995e7fc6ac2, 0x2b841a90bfd56c39, 0x2d9d20d79e1ccfbf, 0x2e57a5db9cc57f5c, 0x2f65bd0836906805, 0x2f7cac3e5982e399, 0x3132863d01623d4f,
    0x31aa47a4925e7382, 0x32eca61ce62247ac, 0x333db6070d30203f, 0x34237b502deaae05, 0x348aeef3787385bf, 0x352c6b6aefafe3f3, 0x354701fb054f73dc, 0x3557a419f0c37c71, 0x3648eb912f8c5a3c,
    0x36770949b9454665, 0x36aec168592e9f5c, 0x36d8cb18ff9b6e71, 0x3766d7869a01caee, 0x37a77769d18268fb, 0x37ad6d50f4d48ae4, 0x386993207f8e9648, 0x38f415d70fa2ab3e, 0x38f953d8efbc0894,
    0x390f92130d2a60c5, 0x392c52adea3342a0, 0x3a0559eb51440185, 0x3ac3d01f56ad9f75, 0x3b6248883ad8449d, 0x3cd550518d50efd2, 0x3d577d116a4e4b97, 0x3d7ec4cabe6aa02a, 0x3e542da42cca3f33,
    0x3eb180f2fda41cef, 0x3efb28f35aa339ac, 0x3f74701ac6b1e3ec, 0x3f76e2b50dca5d53, 0x3f9646c6309ec796, 0x40193816843a2be1, 0x40565a64f7ddfe54, 0x40934042c43ab9e6, 0x40c768a1ca0ff108,
    0x40f1d405f9cdbd32, 0x4128e08ee5909a9b, 0x41913c73e336c052, 0x4191fb0ed5919583, 0x422f4f82f732ca49, 0x4261f9eeede14da1, 0x42891e08350c49d0, 0x42998ad69f26cae3, 0x42a18c4daf96c5e9,
    0x4304bc3504cb4fc8, 0x4331c3076ddd013e, 0x43741cddf990ac14, 0x438856a4ee815891, 0x43c05c3140471e1c, 0x43cda0a7ca2561c9, 0x448c0dc6aab224b9, 0x44c1411c529c924a, 0x4678a7b6129db870,
    0x46b0227326bb322b, 0x46ed61f031e1e6bf, 0x4701fcf25237c066, 0x4752a5a1b46fce8d, 0x4775c9971ec15b58, 0x486248c740617705, 0x48e4bbbbf518a11d, 0x48ef7c31d282c9ad, 0x4999cf5d78b8c6a1,
    0x4a8987929bde57a7, 0x4a92bdab2ae12ef6, 0x4b2cce7406584f5a, 0x4bccf29183659adb, 0x4be3af05eeabd019, 0x4ce48946a876ed53, 0x4d95b3335a945138, 0x4e37e8d39bf0112d, 0x4e4878855e4ff1af,
    0x4e6b8164b2516e11, 0x4e77d1864d266fb9, 0x4ee474efbba9068b, 0x4ee543148b031cba, 0x4f4797693dc94dcd, 0x4fb18f26b0794ac9, 0x4fdec911dfa77787, 0x5012a7d3c737fac1, 0x502a91bd25a5a2dc,
    0x5084286403199e80, 0x50bd4325c1920b46, 0x50d1a19b6ede48bd, 0x515a9ca969b261fa, 0x52411c2b3460cc00, 0x534f4ba66304ba34, 0x53916fe2668c4dd0, 0x5410ae4c13f18961, 0x5495fc5204a08b22,
    0x54a1d072c051ddc9, 0x54fd55bdb701908e, 0x556523c566b3a6b6, 0x5584114e70ab40df, 0x560458eb90540f28, 0x564826d88d0a26fc, 0x5649a9ff6687359f, 0x5656e3fe6d212ac1, 0x5669f5ca4aa09c2f,
    0x566b1910efb10ad0, 0x56dbd28657923219, 0x572fb1e6fc7a2913, 0x575dae74fee50f9c, 0x57b708fdb63aafbb, 0x57bb55dfadfd463b, 0x5845ec1143faaa4e, 0x588056b5018a251e, 0x58b882c3b847fd9e,
    0x59a6a555eb97cf98, 0x59e88166b454eb35, 0x5a3879f99ce1d6db, 0x5a4fedcebaadccc0, 0x5a868ba24c3a593e, 0x5b951b3e5addd1f6, 0x5c0100dd17173fff, 0x5c38b66b3b3b8003, 0x5d70a22958a2e33f,
    0x5ddac2068c588b5d, 0x5ed464bedec3c3fc, 0x5f3dc8aea76e83aa, 0x5f6096ddb080719c, 0x5f66545b0f742549, 0x5fd670469d0c0902, 0x6096a113cbea9f8c, 0x60a5a587f024cd6b, 0x60b9f5bec72ffd2e,
    0x60f1ca58cbb1b3f5, 0x617116a4233b1ac0, 0x619b57bc6b51e7ae, 0x6200d7e0e8434090, 0x62060e7e499720ff, 0x625366eb6cb5bd2e, 0x6254b7999526d23a, 0x632bfd3ec0f7f6e0, 0x63374bee86226394,
    0x639a54ed4a4f10f7, 0x63a2b5c44c4da95c, 0x63b45eb525ee8c7a, 0x643e6bbe42f355ee, 0x645f6f62ae472fcd, 0x6481325953bf8f9c, 0x650bda5dcf87a9fa, 0x65447000b868660f, 0x655b7cea066d85fd,
    0x6592c3ed25a14059, 0x659a5a5bd792bb4f, 0x65afbc657e41b7f3, 0x65e962279f1faf4d, 0x65f57ee542a6fd75, 0x65fa31209eb101bc, 0x6732d13328a3aba4, 0x6755909f9a99e9a6, 0x693716cfa844e292,
    0x695a9450b03bd61a, 0x69863f0095bea098, 0x6a180dd28290f9f9, 0x6a32d2615b73f327, 0x6b1fd62095d620c7, 0x6c3b520c171ad250, 0x6c45eca18c93cd13, 0x6c876ec1483bc551, 0x6cfd9b1ed66e955a,
    0x6d18373defe6ce27, 0x6d76190ac4ce8d1d, 0x6dce06820ac8faf2, 0x6e2dea1d06ddb72e, 0x6e55adcfd70d871f, 0x6e5e209ff5f95b49, 0x6e69bd29653c6781, 0x6eb1716928ec8670, 0x6ee1ad94d33a1308,
    0x6f4d6370d890191c, 0x6f6b06ce84cb6612, 0x7033c381a12b8fd6, 0x709b14cd5f0de2a9, 0x70ae785005b86939, 0x716217c39de8128a, 0x72362870848fd019, 0x724e8b730bb914e3, 0x72a104e06392ce95,
    0x736726d22d8af2a1, 0x73eb5431cdc3e5fc, 0x745244b833220a7e, 0x7458ad32442cbefe, 0x74cb7ea77efd465d, 0x7522d88999c57e04, 0x7590e4f9e38954c1, 0x7593b4501faa820b, 0x77985333a1fdf389,
    0x77e357c161a78120, 0x78504e543b9790f9, 0x789153f7afa49c09, 0x78916190c7cb1ce8, 0x7912e38f9e690f05, 0x7923c414c628a2bb, 0x794f27bc7dc37c8e, 0x799871ec3003bf75, 0x7a270c725d2749c2,
    0x7a33f7e9c7c43119, 0x7a558f7cb7ce5bea, 0x7a8b96577e574632, 0x7aeb0be6ef9ac23b, 0x7b32118dea6de7de, 0x7b91b093d9aa1015, 0x7c15e296698a0949, 0x7c33129ad19ab7ce, 0x7d4ab69923ce9e2e,
    0x7d59ea59238518fe, 0x7d5cbdd50e02e287, 0x7da357a8a9bc7a29, 0x7efb7a042fb0c020, 0x7f8e08d6086b2d3b, 0x809263821aa57357, 0x80a2776bf9c78fae, 0x812ce53a3061ee24, 0x8184eed2afe49ef2,
    0x831cce261df1343c, 0x83d7079dc6d4b6e9, 0x840cb8782b3879b4, 0x84155819d94d2df1, 0x84563e9c30d1b912, 0x84b3003fedc18a58, 0x858f1c8d6e4a3601, 0x86a8a65d54c04163, 0x86d408d71f2a1644,
    0x872078eaaf22fa83, 0x88cf5dad4f9e40e7, 0x88d3f854e7797561, 0x8912730768aa9c3d, 0x89cd8985dc63835f, 0x89d01f11ef975229, 0x89d70b3452fea07f, 0x8a92293e3122094a, 0x8ba47eacb00ef98f,
    0x8cc960539db52cea, 0x8d7372dd1512a639, 0x8f34a3df44256aea, 0x8f3d663bfb5c2d1c, 0x8f6f9936a76d06e4, 0x9015823d384f799c, 0x90a954aa1179e607, 0x90dddde98da89823, 0x917d4addd1ac87ec,
    0x91811488a8cea4c0, 0x924e0453f12bbb14, 0x9250c0aedc3ca60a, 0x925ee1f02c43ae20, 0x92c06e6fa209cb50, 0x93a0c21586acb1b5, 0x940efa9bdc07ba24, 0x94e6ab5f9959c1ff, 0x95609c718c2f56b9,
    0x95ab7da19c6e47d2, 0x95becec679fab224, 0x95cb2e086583182f, 0x967f7f2825740037, 0x96b429da16db2935, 0x9704e6e9eff1fdd6, 0x975aa3a3e9f8948f, 0x9798434d49634f8d, 0x97fd424c9fab0e3e,
    0x980a3787fbfd6399, 0x985dc2287c90d031, 0x986d601fdbc9e99c, 0x9872f624d5e04827, 0x9878422a1297d977, 0x99217eb08cae64b4, 0x997214766958d33b, 0x9993276ea93218f9, 0x99f8ff75f9c29c94,
    0x9a60cb893690c930, 0x9a670f27506889b1, 0x9ac392c6a1cb9f27, 0x9ac86b0705821494, 0x9b3d109f24d64355, 0x9b741a34a0e2395d, 0x9bec8588435d0a6e, 0x9c537cfd80ae35b1, 0x9d5805096e98f153,
    0x9d9295c1856b51aa, 0x9dc5017c3e705a8b, 0x9e816837156c7fa1, 0x9e9128fd766c9821, 0x9ec5679d22a1ffcf, 0xa0153ed43247caaf, 0xa0950180bee9d6df, 0xa16bb18794e5ac0e, 0xa1918fa719544569,
    0xa1a0c2cecd7004cb, 0xa1eee65472d6e499, 0xa2468a1f488a4f27, 0xa27c487c3b0ff1b2, 0xa318cc758eec18b0, 0xa325fd1d9168b235, 0xa4b0fa896419d8a6, 0xa4da670a58ffca7b, 0xa5d4f18c59f7430b,
    0xa60ac5526987a29d, 0xa6134273abd999bf, 0xa640f108b8d44ae7, 0xa7590b1b5ad92834, 0xa7d5f4982ea58810, 0xa7ed449b977b95f0, 0xa807eebdf38e61f0, 0xa8266161408adb08, 0xa86a8e5a338e0a2a,
    0xa8873e890b43c934, 0xa9954cedc1ddfff1, 0xa9c1a3da0b3e7e91, 0xa9d1cba90d928a7a, 0xaa0db253f6b6c70e, 0xaa586cee490bf6d0, 0xabe7f56c9a540755, 0xac00ee8d14f5a9fc, 0xad69454aa66a1d26,
    0xadbeff3243a9c5b5, 0xae0efef593e9e491, 0xae9c301d01167cdb, 0xaec81683760c776a, 0xaeccf1799575640f, 0xaf4de142e3828982, 0xaf559fbbbb833d5e, 0xaf57d7c68ecec513, 0xaf746765fe6b70f8,
    0xafd8094b5074a27c, 0xb06864ed8e0e22dd, 0xb0fd5142d08757ff, 0xb1a14f1c456a03b3, 0xb203adde0fff00cd, 0xb22dac6f6a1a9f8f, 0xb23f117d6a15f0d1, 0xb26cd997e486a62c, 0xb28ee54e10eb74c5,
    0xb2b47526ac49b722, 0xb30137fede8a2e7f, 0xb3e28100acdece02, 0xb4799127501b179b, 0xb569831403ce37d8, 0xb61e8006e4db7ae8, 0xb63e77aa89f686b4, 0xb66058d9b5ceb95e, 0xb6edad15ba22ae83,
    0xb724162e2d429025, 0xb85219336db37484, 0xb8c5947008b9ed1a, 0xba0d86673b28b13b, 0xba13bd3ba6a78b79, 0xba32517d81f7ab27, 0xba849811368c57a1, 0xbad5c529c13b2dfe, 0xbb63409360ce451a,
    0xbb8c2649ca25ae8a, 0xbc09c1ac236894d1, 0xbc7d36d83e878915, 0xbccc57a813e65d92, 0xbce8e35fd649bde2, 0xbd8ea323e3fa49c5, 0xbdcd260461c3106b, 0xbe07276b01a6aeee, 0xbec0c38938bf893b,
    0xbecc8ff5abd20f52, 0xbf1c7ca7087b6707, 0xbf280a48197093a3, 0xbf4b6f5dc8c5783d, 0xc04d8a9d461221d7, 0xc0bcf43a508c6c35, 0xc0f2e36b9e5997e9, 0xc1d8be4af8d743f0, 0xc2adbf33a9b30115,
    0xc2c7b6030773cc69, 0xc2da41750421e4af, 0xc2ee59c084660fa3, 0xc35f4fb17cadacf0, 0xc41f3c578d3f3c80, 0xc434c77d9c3e7321, 0xc44614d6f42c9ab7, 0xc45618f1f7b19b02, 0xc4f38dbe34bcc551,
    0xc614735a649759e2, 0xc6dc1c31648ca783, 0xc70720eca19dde36, 0xc7820cf2ba946167, 0xc815cb858d143d18, 0xc8f16c0a346e0bc1, 0xc8f29f67d5d15847, 0xc947571793ab5a69, 0xc95638309065fb7d,
    0xc99e1ac2f1cdeeba, 0xc9c00ee41a181975, 0xca0ad3d650b23af0, 0xca11d9727958a39d, 0xca27b84a5df8a396, 0xca586a8ff1804aec, 0xcadcf13090b600e5, 0xcb0747d05c3525b7, 0xcb4c587ff14eda55,
    0xcbae5ada18ba1bf6, 0xcc7aaa649eae325e, 0xcc89908785d2f195, 0xcc946d5d7e24a5ec, 0xcd55199bb13596d2, 0xcdda7081fda48d04, 0xce7c3fb6ec446f89, 0xcec13735fbea63e6, 0xcf3b192be5c8f857,
    0xcf77b217f36e374b, 0xcfc1ca075213269a, 0xcfeeffa70203792c, 0xd044088ce0e77ad3, 0xd08ea5747067bec5, 0xd0c4d79e991b94d8, 0xd123f5b347a72241, 0xd16e64cb47994079, 0xd17d0f5c1603f0e4,
    0xd27f43a8810b1f37, 0xd32a2f524e0f0128, 0xd35102360ed61059, 0xd40723b2c8db4296, 0xd44cab4e213e9a01, 0xd4a142ae444aae29, 0xd4d58028e16f9e3c, 0xd5433bef82534957, 0xd579d6aed5d5d443,
    0xd684c3084fd69a50, 0xd696d56c1bd06ebf, 0xd6c2623bbf8abdd4, 0xd71dcda8c53841f1, 0xd7d596c02a881939, 0xd830a91eb94edd68, 0xd83eb4517db56a00, 0xd8f31cae9b8a9043, 0xd90b321714dda234,
    0xd9100f82e408ac9d, 0xd9248372af1e4a48, 0xd9d27f68f4edee84, 0xda76df79418d6fed, 0xdaa17dcf6dc3903c, 0xdad4a3adf41b6aae, 0xdb0b24e96a81d253, 0xdbb0eb0e255a5c8a, 0xdbb727d5b3fc523a,
    0xdc29d4f7d215aae8, 0xdc6cea2df593b11e, 0xdd2a23a755c1a760, 0xddc67db618f91a19, 0xddcc3568136871cd, 0xde74df11d579758c, 0xded3c1ae9eb8ffb8, 0xdee7cee75fd0b728, 0xdf013c4c7634e776,
    0xdf1289466530f8f0, 0xdf853053292cb5bc, 0xdf88b6bf0091bd30, 0xdfcf90500c9627ed, 0xe00c03c71d845f27, 0xe0458a7bd4baee67, 0xe05bbc94f46eb2e6, 0xe15cbad351e05920, 0xe1c066aba7e85485,
    0xe1d41243d57228c9, 0xe1e1e8c1d268197a, 0xe1fb9087e0328e85, 0xe2b21f45be3617c0, 0xe2fc7720b2498692, 0xe395e2b636031d36, 0xe3c4bba13222d2da, 0xe418afc98da69056, 0xe4b161bd4c686721,
    0xe609dabb8ec83d87, 0xe6860deb82cc669c, 0xe6b51d74127c86ea, 0xe728554125ed7427, 0xe7f347d43d7c0a48, 0xe8038b52c3464d13, 0xe87732d0c87c9bfd, 0xe8a8d61c8af46ab4, 0xe9127bf89f47d2a4,
    0xe9af950c3757b7b3, 0xea1c1989e78bf390, 0xea2f0103126ca270, 0xea385babe2e84160, 0xea3d6edf6ead9814, 0xea628717f43937d9, 0xea91d5d802c9100f, 0xeacbd8ffdb4a04f8, 0xeb35df062eedb4a7,
    0xeb3657af7401f372, 0xeb59fbe2d612c3d9, 0xeb71405a7870a0a8, 0xec3ce6177ac7a353, 0xec8c781dc347a76e, 0xed70334f75ad103d, 0xeedba6a0b4ec29bb, 0xef8134ddf94c43f1, 0xf04735ea87b92c7e,
    0xf08b80fdd3e88128, 0xf0fd1007fdb113f5, 0xf147efe5c281bc57, 0xf1d58f4d950de268, 0xf21e4d03c79e1fab, 0xf24d93d3613c14da, 0xf2aaa1c5d412f24d, 0xf304efd475d733f4, 0xf3961e8971276243,
    0xf4244b06f39f2e48, 0xf4324da801e6c3ed, 0xf46d549513595407, 0xf46ee74b341362e9, 0xf4777e8e6043cc2e, 0xf49a2ca76cd7fe72, 0xf4e95be04706749c, 0xf57a012cd27705ff, 0xf5ea00a18b51c8b1,
    0xf643a2b00236f4b6, 0xf653241ba5e2c556, 0xf6584d576710b609, 0xf67e4c3b99942ce6, 0xf84c7a8df307553e, 0xf8fec43401aea665, 0xf91ff1ee770b2f29, 0xf9738baf4a6eccfd, 0xf9cdf7d2419b94f9,
    0xfa856f99b04c4537, 0xfab9608a05fc0cfa, 0xfac435a91c59a8da, 0xfb74846ad0e875eb, 0xfc0b778bb175d7f1, 0xfc2824212486df16, 0xfc435226955712d4, 0xfce83cb6d5a04ff8, 0xfd58bbe9b425e299,
    0xfd6b7bcc928f214d, 0xfe2686433fa0fdcc, 0xfe77ac7da70f797d, 0xfea394b034635051, 0xfeafa9ea22a76d32, 0xff035ac81466144c, 0xff0a199ad9b8c812,
];

/// The number the words of `text` make, without the answer's own number in the list and the skill or class it asks for.
pub(super) fn number(text: &str) -> u64 {
    let mut said = text.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(text, |(_, said)| said);
    while let Some((_, rest)) = said.strip_prefix('[').and_then(|s| s.split_once(']')) {
        said = rest.trim_start();
    }
    let letters = said.bytes().filter(u8::is_ascii_alphanumeric).map(|b| b.to_ascii_lowercase());
    letters.fold(0xcbf2_9ce4_8422_2325, |sum, b| (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Whether nobody but the Dark Urge is offered this answer.
pub(super) fn only_the_urge_s(text: &str) -> bool {
    ONLY_THE_URGE_S.binary_search(&number(text)).is_ok()
}

/// What is left of the answers `offered` to the Dark Urge with its own taken out: all but those `wished` for (the scene's and the objective's words). All of them where
/// that would leave none that is civil and not on the list to `avoid`: a talk of the Urge's alone.
pub(super) fn held_back(offered: Vec<Answer>, wished: &[&str], avoid: &[&str]) -> Vec<Answer> {
    let asked = |text: &str| wished.iter().any(|w| text.to_lowercase().contains(&w.to_lowercase()));
    let left: Vec<Answer> = offered.iter().filter(|a| !only_the_urge_s(&a.text) || asked(&a.text)).cloned().collect();
    if left.iter().any(|a| civil(&a.text.to_lowercase(), avoid)) {
        left
    } else {
        offered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers with these texts.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().zip(1..).map(|(t, id)| Answer { id, text: t.to_string() }).collect()
    }

    #[test]
    fn the_urge_s_own_answers_are_known_by_their_words() {
        assert!(ONLY_THE_URGE_S.windows(2).all(|w| w[0] < w[1]), "in order, for the search");
        assert!(only_the_urge_s("1. Imagine hacking the grabby paw off.") && only_the_urge_s("3. [STRENGTH] Ignore the urge to maim. Grab the hand and pull."));
        assert!(!only_the_urge_s("2. Take the hand offered to you.") && !only_the_urge_s("Leave."));
    }

    #[test]
    fn they_are_given_only_where_they_are_wished_for_or_nothing_civil_is_left() {
        let hand = offered(&["1. Imagine hacking the grabby paw off.", "2. Take the hand offered to you.", "3. Leave."]);
        let texts = |answers: Vec<Answer>| answers.into_iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(texts(held_back(hand.clone(), &[], &[])), [2, 3], "the ids stay those of the screen");
        assert_eq!(texts(held_back(hand.clone(), &["grabby paw"], &[])), [1, 2, 3]);
        let alone = offered(&["1. Imagine hacking the grabby paw off.", "2. Attack."]);
        assert_eq!(texts(held_back(alone, &[], &[])), [1, 2], "a talk of the Urge's alone");
    }
}
