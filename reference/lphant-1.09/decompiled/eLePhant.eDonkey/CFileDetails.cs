using System;
using System.Collections;
using System.IO;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CFileDetails
{
	private bool m_Loaded;

	private sFileDetails m_Details;

	public sFileDetails Details
	{
		get
		{
			if (!m_Loaded)
			{
				m_GetInfo();
			}
			return m_Details;
		}
	}

	public string FileName
	{
		get
		{
			return m_Details.FileName;
		}
		set
		{
			m_Details.FileName = value;
		}
	}

	public string DiskFileName
	{
		get
		{
			return m_Details.DiskFileName;
		}
		set
		{
			m_Details.DiskFileName = value;
		}
	}

	public CFileDetails()
	{
		m_Loaded = false;
		m_Details.ListDetails = new Hashtable();
	}

	public CFileDetails(string diskFileName, string fileName)
	{
		m_Loaded = false;
		m_Details.DiskFileName = diskFileName;
		m_Details.FileName = fileName;
		m_Details.ListDetails = new Hashtable();
	}

	public CFileDetails(string diskFileName)
	{
		m_Loaded = false;
		m_Details.DiskFileName = diskFileName;
		m_Details.ListDetails = new Hashtable();
	}

	private bool m_GetInfo()
	{
		m_Loaded = false;
		string fileName = m_Details.FileName;
		string diskFileName = m_Details.DiskFileName;
		FileStream fileStream;
		try
		{
			fileStream = new FileStream(diskFileName, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
		}
		catch
		{
			m_Loaded = false;
			return m_Loaded;
		}
		if (!m_Loaded)
		{
			m_Loaded = m_AviInfo(fileStream);
		}
		fileStream.Close();
		return m_Loaded;
	}

	private string m_BitsToString(int bits)
	{
		return bits.ToString();
	}

	private string m_SecsToString(int secs)
	{
		return new TimeSpan(0, 0, secs).ToString();
	}

	private bool m_AviInfo(FileStream knownfile)
	{
		try
		{
			if (m_Details.ListDetails.ContainsKey(Constants.Avi.Size))
			{
				return true;
			}
			BinaryReader binaryReader = new BinaryReader(knownfile);
			knownfile.Position = 8L;
			string text = new string(binaryReader.ReadChars(3));
			if (text == "AVI")
			{
				m_Details.Type = 1;
				knownfile.Position = 4L;
				int num = binaryReader.ReadInt32();
				m_Details.ListDetails.Add(Constants.Avi.Size, m_BitsToString(num));
				knownfile.Position = 28L;
				int num2 = binaryReader.ReadInt32();
				int num3 = 32;
				int num4 = num3 + num2 + 20;
				knownfile.Position = num3;
				int num5 = binaryReader.ReadInt32();
				knownfile.Position = num3 + 16;
				int num6 = binaryReader.ReadInt32();
				double num7 = 1000000.0 / (double)num5;
				m_Details.ListDetails.Add(Constants.Avi.VFps, num7 + " fps");
				int num8 = (int)((double)num6 / num7);
				m_Details.ListDetails.Add(Constants.Avi.Length, m_SecsToString(num8));
				knownfile.Position = num3 + 32;
				int num9 = binaryReader.ReadInt32();
				m_Details.ListDetails.Add(Constants.Avi.Width, num9 + " pxs");
				knownfile.Position = num3 + 36;
				int num10 = binaryReader.ReadInt32();
				m_Details.ListDetails.Add(Constants.Avi.Height, num10 + " pxs");
				knownfile.Position = num4 + 4;
				string text2 = new string(binaryReader.ReadChars(4));
				switch (text2)
				{
				case "div3":
					text2 = "DivX MPEG-4 v3";
					break;
				case "div4":
					text2 = "DivX MPEG-4 v4";
					break;
				case "divx":
					text2 = "DivX 4/5";
					break;
				case "div2":
					text2 = "MS MPEG-4 v2";
					break;
				case "mp43":
					text2 = "Microcrap MPEG-4 v3";
					break;
				case "mp42":
					text2 = "Microcrap MPEG-4 v2";
					break;
				}
				m_Details.ListDetails.Add(Constants.Avi.VCodec, text2);
				knownfile.Position = num3 + num2 + 4;
				int num11 = binaryReader.ReadInt32();
				int num12 = num4 + num11 + 8;
				knownfile.Position = num12 - 4;
				int num13 = binaryReader.ReadInt32();
				knownfile.Position = num12 + num13 + 8;
				int num14 = binaryReader.ReadInt16();
				m_Details.ListDetails.Add(Constants.Avi.ACodec, num14 switch
				{
					0 => "Unknown", 
					1 => "PCM", 
					2 => "ADPCM", 
					3 => "IEEE_FLOAT", 
					4 => "VSELP", 
					5 => "IBM_CVSD", 
					6 => "ALAW", 
					7 => "MULAW", 
					8 => "DTS", 
					9 => "DRM", 
					16 => "OKI_ADPCM", 
					17 => "DVI_ADPCM", 
					18 => "MEDIASPACE_ADPCM", 
					19 => "SIERRA_ADPCM", 
					20 => "G723_ADPCM", 
					21 => "DIGISTD", 
					22 => "DIGIFIX", 
					23 => "DIALOGIC_OKI_ADPCM", 
					24 => "MEDIAVISION_ADPCM", 
					25 => "CU_CODEC", 
					32 => "YAMAHA_ADPCM", 
					33 => "SONARC", 
					34 => "DSPGROUP_TRUESPEECH", 
					35 => "ECHOSC1", 
					36 => "AUDIOFILE_AF36", 
					37 => "APTX", 
					38 => "AUDIOFILE_AF10", 
					39 => "PROSODY_1612", 
					40 => "LRC", 
					48 => "DOLBY_AC2", 
					49 => "GSM610", 
					50 => "MSNAUDIO", 
					51 => "ANTEX_ADPCME", 
					52 => "CONTROL_RES_VQLPC", 
					53 => "DIGIREAL", 
					54 => "DIGIADPCM", 
					55 => "CONTROL_RES_CR10", 
					56 => "NMS_VBXADPCM", 
					57 => "CS_IMAADPCM", 
					58 => "ECHOSC3", 
					59 => "ROCKWELL_ADPCM", 
					60 => "ROCKWELL_DIGITALK", 
					61 => "XEBEC", 
					64 => "G721_ADPCM", 
					65 => "G728_CELP", 
					66 => "MSG723", 
					80 => "MPEG", 
					82 => "RT24", 
					83 => "PAC", 
					85 => "MPEG Layer 3", 
					89 => "LUCENT_G723", 
					96 => "CIRRUS", 
					97 => "ESPCM", 
					98 => "VOXWARE", 
					99 => "CANOPUS_ATRAC", 
					100 => "G726_ADPCM", 
					101 => "G722_ADPCM", 
					103 => "DSAT_DISPLAY", 
					105 => "VOXWARE_BYTE_ALIGNED", 
					112 => "VOXWARE_AC8", 
					113 => "VOXWARE_AC10", 
					114 => "VOXWARE_AC16", 
					115 => "VOXWARE_AC20", 
					116 => "VOXWARE_RT24", 
					117 => "VOXWARE_RT29", 
					118 => "VOXWARE_RT29HW", 
					119 => "VOXWARE_VR12", 
					120 => "VOXWARE_VR18", 
					121 => "VOXWARE_TQ40", 
					128 => "SOFTSOUND", 
					129 => "VOXWARE_TQ60", 
					130 => "MSRT24", 
					131 => "G729A", 
					132 => "MVI_MVI2", 
					133 => "DF_G726", 
					134 => "DF_GSM610", 
					136 => "ISIAUDIO", 
					137 => "ONLIVE", 
					145 => "SBC24", 
					146 => "DOLBY_AC3_SPDIF", 
					147 => "MEDIASONIC_G723", 
					148 => "PROSODY_8KBPS", 
					151 => "ZYXEL_ADPCM", 
					152 => "PHILIPS_LPCBB", 
					153 => "PACKED", 
					160 => "MALDEN_PHONYTALK", 
					256 => "RHETOREX_ADPCM", 
					257 => "IRAT", 
					273 => "VIVO_G723", 
					274 => "VIVO_SIREN", 
					291 => "DIGITAL_G723", 
					293 => "SANYO_LD_ADPCM", 
					304 => "SIPROLAB_ACEPLNET", 
					305 => "SIPROLAB_ACELP4800", 
					306 => "SIPROLAB_ACELP8V3", 
					307 => "SIPROLAB_G729", 
					308 => "SIPROLAB_G729A", 
					309 => "SIPROLAB_KELVIN", 
					320 => "G726ADPCM", 
					336 => "QUALCOMM_PUREVOICE", 
					337 => "QUALCOMM_HALFRATE", 
					341 => "TUBGSM", 
					352 => "MSAUDIO1", 
					368 => "UNISYS_NAP_ADPCM", 
					369 => "UNISYS_NAP_ULAW", 
					370 => "UNISYS_NAP_ALAW", 
					371 => "UNISYS_NAP_16K", 
					512 => "CREATIVE_ADPCM", 
					514 => "CREATIVE_FASTSPEECH8", 
					515 => "CREATIVE_FASTSPEECH10", 
					528 => "UHER_ADPCM", 
					544 => "QUARTERDECK", 
					560 => "ILINK_VC", 
					576 => "RAW_SPORT", 
					577 => "ESST_AC3", 
					592 => "IPI_HSX", 
					593 => "IPI_RPELP", 
					608 => "CS2", 
					624 => "SONY_SCX", 
					768 => "FM_TOWNS_SND", 
					1024 => "BTV_DIGITAL", 
					1025 => "IMC", 
					1104 => "QDESIGN_MUSIC", 
					1664 => "VME_VMPCM", 
					1665 => "TPC", 
					4096 => "OLIGSM", 
					4097 => "OLIADPCM", 
					4098 => "OLICELP", 
					4099 => "OLISBC", 
					4100 => "OLIOPR", 
					4352 => "LH_CODEC", 
					5120 => "NORRIS", 
					5376 => "SOUNDSPACE_MUSICOMPRESS", 
					353 => "DivX Audio", 
					8192 => "AC3-Digital", 
					_ => "Unknown", 
				});
				knownfile.Position = num12 + 2 + num13 + 8;
				int num15 = binaryReader.ReadInt16();
				string value = num15 switch
				{
					1 => "1 (mono)", 
					2 => "2 (stereo)", 
					5 => "5.1 (surround)", 
					_ => num15.ToString(), 
				};
				m_Details.ListDetails.Add(Constants.Avi.AChannel, value);
				knownfile.Position = num12 + 4 + num13 + 8;
				string text3 = binaryReader.ReadInt32().ToString();
				m_Details.ListDetails.Add(Constants.Avi.ASampleRate, text3 + " Hz");
				knownfile.Position = num12 + 8 + num13 + 8;
				int num16 = binaryReader.ReadInt32();
				m_Details.ListDetails.Add(Constants.Avi.ABitrate, num16 + " Kbps");
				string text4 = ((uint)((num / num8 - num16) / 128)).ToString();
				m_Details.ListDetails.Add(Constants.Avi.VBitrate, text4 + " Kbps");
				return true;
			}
			return false;
		}
		catch (Exception)
		{
			return false;
		}
	}
}
