using System;
using System.Collections;
using System.IO;
using System.Text.RegularExpressions;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CFile
{
	public byte[] FileHash;

	private Thread m_CompleteFileThread;

	private ArrayList m_HashSet;

	private ArrayList m_CrumbsHashSet;

	private byte[] m_ChunksStatus;

	private bool m_Completed = false;

	private string m_FileName;

	private string m_PartFileName;

	private string m_FileFolder;

	private string m_CompleteName;

	private string m_MetFile = "";

	private string m_CompleteNameMet = "";

	private uint m_FileSize;

	private uint m_Transferred;

	private uint m_LastSeenComplete;

	private uint m_FileType;

	private ushort m_NumChunks;

	private DateTime m_FileDate;

	private Protocol.FileState m_FileStatus;

	private Constants.Priority m_DownPriority;

	private Constants.Priority m_UpPriority;

	private bool m_isReadingFile = false;

	private bool m_isWritingFile = false;

	private FileStream m_MyFile;

	private bool m_LoadedFile = false;

	private bool m_ReadingReady = false;

	private bool m_isEmpty = true;

	private SortedList m_Gaps;

	private SortedList m_RequestingBlocks;

	private ArrayList m_UnknownParameters;

	private string m_MyComment;

	private byte m_MyRating;

	private ArrayList m_CorruptedChunks;

	private CFileDetails m_FileDetails;

	private Protocol.PartMet m_FileFormat;

	private uint m_CategoryID;

	private uint m_MaxSources;

	public sFileDetails Details => m_FileDetails.Details;

	public bool Empty => m_isEmpty;

	public bool Completed => m_Completed;

	public string FileName
	{
		get
		{
			return m_FileName;
		}
		set
		{
			if (!m_Completed)
			{
				m_FileName = value;
				m_FileDetails.FileName = m_FileName;
				return;
			}
			string directoryName = Path.GetDirectoryName(m_CompleteName);
			File.Move(m_CompleteName, Path.Combine(directoryName, value));
			m_FileName = value;
			m_FileDetails.FileName = m_FileName;
			m_CompleteName = Path.Combine(directoryName, value);
			CKernel.FilesList.SaveList("");
		}
	}

	public string CompleteName => m_CompleteName;

	public byte[] ChunksStatus
	{
		get
		{
			if (m_ChunksStatus == null || m_ChunksStatus.Length == 0)
			{
				m_ChunksStatus = new byte[CHash.GetChunksCount(m_FileSize)];
				for (int i = 0; i != m_ChunksStatus.Length; i++)
				{
					m_ChunksStatus[i] = 0;
				}
			}
			return m_ChunksStatus;
		}
	}

	public byte[] InterfaceChunkStatus
	{
		get
		{
			if (ChunksStatus != null)
			{
				byte[] array = (byte[])ChunksStatus.Clone();
				if (m_RequestingBlocks != null && m_RequestingBlocks.Count > 0)
				{
					for (int i = 0; i < m_RequestingBlocks.Count; i++)
					{
						byte b = (byte)CHash.GetChunkNumberAt((uint)m_RequestingBlocks.GetKey(i));
						if (array[b] != 2 && array[b] != 3)
						{
							array[b] = 4;
						}
					}
				}
				return array;
			}
			return null;
		}
	}

	public Protocol.FileState FileStatus
	{
		get
		{
			return m_FileStatus;
		}
		set
		{
			m_FileStatus = value;
			if (value != Protocol.FileState.Complete)
			{
				SaveMet();
			}
		}
	}

	public uint Transferred => m_Transferred;

	public ArrayList CrumbsHashSet
	{
		get
		{
			return m_CrumbsHashSet;
		}
		set
		{
			m_CrumbsHashSet = value;
		}
	}

	public ArrayList HashSet
	{
		get
		{
			return m_HashSet;
		}
		set
		{
			if (m_NumChunks == 0 && value != null)
			{
				m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
				m_ChunksStatus = new byte[m_NumChunks];
				for (int i = 0; i != m_ChunksStatus.Length; i++)
				{
					m_ChunksStatus[i] = 0;
				}
				m_HashSet = value;
			}
		}
	}

	public SortedList Gaps => m_Gaps;

	public SortedList RequestingBlocks => m_RequestingBlocks;

	public uint FileType => m_FileType;

	public uint FileSize => m_FileSize;

	public ushort NumChunks => m_NumChunks;

	public DateTime FileDate => m_FileDate;

	public Constants.Priority UpPriority
	{
		get
		{
			return m_UpPriority;
		}
		set
		{
			m_UpPriority = value;
		}
	}

	public Constants.Priority DownPriority
	{
		get
		{
			return m_DownPriority;
		}
		set
		{
			m_DownPriority = value;
		}
	}

	public string Comment
	{
		get
		{
			return m_MyComment;
		}
		set
		{
			m_MyComment = value;
			if (!m_Completed)
			{
				SaveMet();
			}
			lock (CKernel.Queue.List.SyncRoot)
			{
				foreach (CClient item in CKernel.Queue.List)
				{
					item.ResetSentComment();
				}
			}
		}
	}

	public byte Rating
	{
		get
		{
			return m_MyRating;
		}
		set
		{
			m_MyRating = value;
			if (!m_Completed)
			{
				SaveMet();
			}
			lock (CKernel.Queue.List.SyncRoot)
			{
				foreach (CClient item in CKernel.Queue.List)
				{
					item.ResetSentComment();
				}
			}
		}
	}

	public bool HasComment
	{
		get
		{
			if (m_MyRating <= 0 || m_MyRating >= 4)
			{
				if (m_MyComment != null)
				{
					return m_MyComment.Length > 0;
				}
				return false;
			}
			return true;
		}
	}

	public uint CategoryID
	{
		get
		{
			return m_CategoryID;
		}
		set
		{
			m_CategoryID = value;
		}
	}

	public uint MaxSources
	{
		get
		{
			if (m_MaxSources == 0)
			{
				return (uint)CKernel.Preferences.GetInt("MaxSourcesPerFile");
			}
			return m_MaxSources;
		}
		set
		{
			m_MaxSources = value;
		}
	}

	public uint MaxSourcesInt => m_MaxSources;

	public CFile()
	{
	}

	public CFile(byte[] in_FileHash, DateTime in_fecha, string in_m_FileFolder, string in_nombreFichero, uint in_m_FileSize, Constants.Priority in_Prioridad, byte permisos, ArrayList in_HashSet, string in_strComment, byte in_rating)
	{
		FileHash = in_FileHash;
		m_FileName = in_nombreFichero;
		m_FileFolder = in_m_FileFolder;
		m_FileSize = in_m_FileSize;
		m_Transferred = in_m_FileSize;
		m_FileStatus = Protocol.FileState.Complete;
		m_UpPriority = in_Prioridad;
		permisos = permisos;
		m_Completed = true;
		m_isEmpty = false;
		m_HashSet = in_HashSet;
		m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
		m_MyComment = in_strComment;
		m_MyRating = in_rating;
		m_ChunksStatus = new byte[m_NumChunks];
		for (int i = 0; i != m_ChunksStatus.Length; i++)
		{
			m_ChunksStatus[i] = 3;
		}
		m_CompleteName = Path.Combine(m_FileFolder, m_FileName);
		m_FileDate = default(DateTime);
		m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
		DateTime.Compare(in_fecha, m_FileDate);
		m_FileType = 2u;
		m_FileDetails = new CFileDetails(m_CompleteName, m_FileName);
		m_MaxSources = 0u;
	}

	public CFile(byte[] in_FileHash, string in_realfilename, uint in_FileSize)
	{
		string text = CKernel.Preferences.GetStringArray("TempFolders")[0];
		uint num = 1u;
		if (!Directory.Exists(text))
		{
			Directory.CreateDirectory(text);
		}
		while (File.Exists(Path.Combine(text, num.ToString("000") + ".part")))
		{
			num++;
		}
		string partFileName = num.ToString("000") + ".part";
		FileHash = in_FileHash;
		m_FileName = in_realfilename;
		m_PartFileName = partFileName;
		m_FileFolder = text;
		m_FileSize = in_FileSize;
		m_MyComment = "";
		m_CompleteName = Path.Combine(m_FileFolder, m_PartFileName);
		m_MetFile = m_PartFileName + ".met";
		m_CompleteNameMet = m_CompleteName + ".met";
		m_Transferred = 0u;
		m_UpPriority = Constants.Priority.Normal;
		m_DownPriority = Constants.Priority.Normal;
		m_NumChunks = 0;
		if (m_CreateWriteFile())
		{
			m_ChunksStatus = new byte[m_NumChunks];
			for (int i = 0; i != m_ChunksStatus.Length; i++)
			{
				m_ChunksStatus[i] = 0;
			}
			m_HashSet = new ArrayList(m_NumChunks);
			m_Gaps = new SortedList();
			m_RequestingBlocks = new SortedList();
			m_Gaps.Add(0u, m_FileSize - 1);
			m_FileDate = default(DateTime);
			m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
			SaveMet();
			SaveMetBackup();
		}
		m_CategoryID = CKernel.CategoriesList.GetAutoCategory(in_realfilename);
		m_FileDetails = new CFileDetails(m_CompleteName, m_FileName);
		m_FileType = 2u;
		m_MaxSources = 0u;
	}

	public CFile(string in_m_FileFolder, string in_filename)
	{
		m_PartFileName = in_filename;
		m_FileFolder = in_m_FileFolder;
		m_CompleteName = Path.Combine(m_FileFolder, m_PartFileName);
		m_MetFile = m_PartFileName + ".met";
		m_CompleteNameMet = m_CompleteName + ".met";
		m_MyComment = "";
		m_Gaps = new SortedList();
		m_UnknownParameters = new ArrayList();
		m_RequestingBlocks = new SortedList();
		m_MaxSources = 0u;
		if (m_LoadMet())
		{
			DateTime dateTime = default(DateTime);
			dateTime = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
			m_Completed = false;
			m_OpenFileWrite();
			m_LoadChunkStatus();
			if (DateTime.Compare(dateTime, m_FileDate) != 0)
			{
				m_FileDate = dateTime;
			}
			m_FileDetails = new CFileDetails(m_CompleteName, m_FileName);
			if (m_Gaps.Count == 0)
			{
				if (m_HashSet.Count > 0)
				{
					CheckCompleteFile();
				}
				else
				{
					m_Gaps.Add(0u, m_FileSize - 1);
				}
			}
		}
		else
		{
			FileHash = null;
			CLog.Log(Constants.Log.Notify, "Error loading MET file: " + m_CompleteNameMet);
		}
		m_FileType = 2u;
	}

	~CFile()
	{
		try
		{
			if (m_CompleteFileThread != null && m_CompleteFileThread.IsAlive)
			{
				m_CompleteFileThread.Abort();
			}
		}
		catch
		{
		}
		if (m_LoadedFile)
		{
			m_CloseFileWrite();
			SaveMet();
		}
	}

	private bool m_LoadMet()
	{
		return m_LoadMet(m_CompleteNameMet);
	}

	private void m_LoadMetParameters(BinaryReader reader)
	{
		uint num = reader.ReadUInt32();
		for (uint num2 = 0u; num2 != num; num2++)
		{
			CParameterReader cParameterReader = new CParameterReader(reader);
			_ = cParameterReader.nombreParam;
			_ = cParameterReader.id;
			switch ((Protocol.FileTag)cParameterReader.id)
			{
			case Protocol.FileTag.Name:
				m_FileName = cParameterReader.valorString;
				continue;
			case Protocol.FileTag.Size:
				m_FileSize = cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.Priority:
				m_DownPriority = (Constants.Priority)cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.UploadPriority:
				m_UpPriority = (Constants.Priority)cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.Transfered:
				m_Transferred = cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.LastSeenComplete:
				m_LastSeenComplete = cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.State:
				m_FileStatus = (Protocol.FileState)cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.Comment:
				m_MyComment = cParameterReader.valorString;
				continue;
			case Protocol.FileTag.Rating:
				m_MyRating = (byte)cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.CorruptedPart:
				if (m_CorruptedChunks == null)
				{
					m_CorruptedChunks = new ArrayList();
				}
				m_CorruptedChunks.Add((int)cParameterReader.valorNum);
				continue;
			case Protocol.FileTag.Category:
				m_CategoryID = cParameterReader.valorNum;
				continue;
			}
			if (cParameterReader.nombreParam != null)
			{
				if ((byte)cParameterReader.nombreParam.ToCharArray()[0] == 9)
				{
					uint valorNum = cParameterReader.valorNum;
					cParameterReader = new CParameterReader(reader);
					num2++;
					if ((byte)cParameterReader.nombreParam.ToCharArray()[0] == 10)
					{
						uint valorNum2 = cParameterReader.valorNum;
						if (m_FileFormat != Protocol.PartMet.eDonkeyOld || cParameterReader.nombreParam.IndexOf(" ") <= 0)
						{
							m_AddGap(valorNum, valorNum2 - 1);
						}
					}
				}
				else if (cParameterReader.nombreParam == "lphantMaxSources")
				{
					m_MaxSources = cParameterReader.valorNum;
				}
				else if (cParameterReader.nombreParam == "lphantComment")
				{
					m_MyComment = cParameterReader.valorString;
				}
				else if (cParameterReader.nombreParam == "lphantRating")
				{
					m_MyRating = (byte)cParameterReader.valorNum;
				}
				else
				{
					m_UnknownParameters.Add(cParameterReader);
				}
			}
			else
			{
				m_UnknownParameters.Add(cParameterReader);
			}
		}
	}

	private void m_AddGap(uint start, uint end)
	{
		if (end >= m_FileSize)
		{
			end = m_FileSize - 1;
		}
		if (end == m_FileSize - 2)
		{
			end = m_FileSize - 1;
		}
		if (end >= start && end >= 0 && start >= 0 && end < m_FileSize && start < m_FileSize)
		{
			m_FillGap(start, end);
			m_Gaps.Add(start, end);
		}
	}

	private void m_RepairLphantOldGaps()
	{
		bool flag = false;
		if ((uint)m_Gaps.GetByIndex(m_Gaps.Count - 1) == m_FileSize - 2 && m_MyFile.Length <= m_FileSize - 2)
		{
			flag = true;
		}
		if (!flag)
		{
			for (int i = 0; i < m_Gaps.Count; i++)
			{
				if (!m_IsInGaps((uint)m_Gaps.GetByIndex(i) + 1, (uint)m_Gaps.GetByIndex(i) + 1) && (m_CorruptedChunks == null || (m_CorruptedChunks != null && !m_CorruptedChunks.Contains(((uint)m_Gaps.GetByIndex(i) + 1) / 9728000))) && m_MyFile.Length > (uint)m_Gaps.GetByIndex(i) + 1)
				{
					m_MyFile.Seek((uint)m_Gaps.GetByIndex(i) + 1, SeekOrigin.Begin);
					if (m_MyFile.ReadByte() != 0)
					{
						flag = false;
						break;
					}
					flag = true;
				}
			}
		}
		if (flag)
		{
			for (int j = 0; j < m_Gaps.Count; j++)
			{
				m_Gaps.SetByIndex(j, (uint)m_Gaps.GetByIndex(j) + 1);
			}
			SaveMet();
		}
	}

	private bool m_LoadMetEdonkeyOld(string metfile)
	{
		m_UnknownParameters = new ArrayList();
		FileStream fileStream;
		try
		{
			fileStream = File.OpenRead(metfile);
		}
		catch
		{
			if (metfile == m_CompleteNameMet)
			{
				CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". File not found. Trying to recover from backup file.");
				return m_LoadMet(m_CompleteNameMet + ".backup");
			}
			return false;
		}
		BinaryReader binaryReader = new BinaryReader(fileStream);
		try
		{
			if (binaryReader.ReadByte() != 224 || binaryReader.ReadByte() != 2)
			{
				binaryReader.Close();
				fileStream.Close();
				if (metfile == m_CompleteNameMet)
				{
					CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Header not match. Trying to recover from backup file.");
					return m_LoadMet(m_CompleteNameMet + ".backup");
				}
				return false;
			}
			byte[] array = new byte[4];
			binaryReader.BaseStream.Seek(24L, SeekOrigin.Begin);
			array = binaryReader.ReadBytes(4);
			binaryReader.BaseStream.Seek(2L, SeekOrigin.Begin);
			if (array[0] == 0 && array[1] == 0 && array[2] == 2 && array[3] == 1)
			{
				ref DateTime fileDate = ref m_FileDate;
				fileDate = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
				FileHash = binaryReader.ReadBytes(16);
				m_LoadMetParameters(binaryReader);
				if (binaryReader.BaseStream.Position < binaryReader.BaseStream.Length)
				{
					binaryReader.ReadByte();
					m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
					m_HashSet = new ArrayList(m_NumChunks);
					for (uint num = 0u; num < m_NumChunks; num++)
					{
						if (binaryReader.BaseStream.Position + 16 >= binaryReader.BaseStream.Length)
						{
							break;
						}
						byte[] array2 = new byte[16];
						array2 = binaryReader.ReadBytes(16);
						m_HashSet.Add(array2);
					}
					CHash.DoHashSetHash(m_HashSet);
				}
			}
			else
			{
				ref DateTime fileDate2 = ref m_FileDate;
				fileDate2 = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
				FileHash = binaryReader.ReadBytes(16);
				m_FileFormat = Protocol.PartMet.eDonkeyOld;
				m_LoadMetParameters(binaryReader);
				m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
				m_HashSet = new ArrayList(m_NumChunks);
				m_CrumbsHashSet = new ArrayList((ushort)CHash.GetCrumbsCount(m_FileSize));
				if (binaryReader.PeekChar() >= 0)
				{
					if (m_NumChunks > 1 && binaryReader.ReadByte() == 1)
					{
						for (uint num2 = 0u; num2 != m_NumChunks; num2++)
						{
							m_HashSet.Add(binaryReader.ReadBytes(16));
						}
					}
					if (binaryReader.PeekChar() >= 0 && binaryReader.ReadByte() == 1)
					{
						for (uint num3 = 0u; num3 != CHash.GetCrumbsCount(m_FileSize); num3++)
						{
							m_CrumbsHashSet.Add(binaryReader.ReadBytes(8));
						}
					}
				}
			}
		}
		catch
		{
			binaryReader.Close();
			fileStream.Close();
			if (metfile == m_CompleteNameMet)
			{
				CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Error in data. Trying to recover from backup file.");
				return m_LoadMetEdonkeyOld(m_CompleteNameMet + ".backup");
			}
			return false;
		}
		binaryReader.Close();
		fileStream.Close();
		return true;
	}

	private bool m_LoadMet(string metfile)
	{
		m_UnknownParameters = new ArrayList();
		FileStream fileStream;
		try
		{
			fileStream = File.OpenRead(metfile);
		}
		catch
		{
			if (metfile == m_CompleteNameMet)
			{
				CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". File not found. Trying to recover from backup file.");
				return m_LoadMet(m_CompleteNameMet + ".backup");
			}
			return false;
		}
		BinaryReader binaryReader = new BinaryReader(fileStream);
		try
		{
			if (binaryReader.ReadByte() != 224)
			{
				binaryReader.Close();
				fileStream.Close();
				if (metfile == m_CompleteNameMet)
				{
					CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Header not match. Trying to recover from backup file.");
					return m_LoadMet(m_CompleteNameMet + ".backup");
				}
				return false;
			}
			ref DateTime fileDate = ref m_FileDate;
			fileDate = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
			FileHash = binaryReader.ReadBytes(16);
			m_NumChunks = binaryReader.ReadUInt16();
			m_HashSet = new ArrayList(m_NumChunks);
			for (uint num = 0u; num != m_NumChunks; num++)
			{
				m_HashSet.Add(binaryReader.ReadBytes(16));
			}
			m_LoadMetParameters(binaryReader);
			if (m_FileSize % 9728000 == 0)
			{
				m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
			}
		}
		catch
		{
			binaryReader.Close();
			fileStream.Close();
			if (metfile == m_CompleteNameMet)
			{
				if (m_LoadMetEdonkeyOld(m_CompleteNameMet))
				{
					return true;
				}
				CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Error in data. Trying to recover from backup file.");
				return m_LoadMet(m_CompleteNameMet + ".backup");
			}
			return false;
		}
		m_FileFormat = Protocol.PartMet.eMule;
		binaryReader.Close();
		fileStream.Close();
		return true;
	}

	private bool m_MetFileCorrect(string nameFile)
	{
		FileStream fileStream;
		try
		{
			fileStream = File.OpenRead(nameFile);
		}
		catch
		{
			return false;
		}
		BinaryReader binaryReader = new BinaryReader(fileStream);
		try
		{
			if (binaryReader.ReadByte() != 224)
			{
				binaryReader.Close();
				fileStream.Close();
				return false;
			}
		}
		catch
		{
			binaryReader.Close();
			fileStream.Close();
			return false;
		}
		binaryReader.Close();
		fileStream.Close();
		return true;
	}

	private void m_SaveParameters(BinaryWriter writer)
	{
		uint num = (uint)(7 + 2 * m_Gaps.Count);
		if (m_CorruptedChunks != null && m_CorruptedChunks.Count > 0)
		{
			num += (uint)m_CorruptedChunks.Count;
		}
		if (m_UnknownParameters != null)
		{
			num += (uint)m_UnknownParameters.Count;
		}
		if (m_MyRating > 0)
		{
			num++;
		}
		if (m_MyComment != null && m_MyComment != "")
		{
			num++;
		}
		if (m_CategoryID != 0)
		{
			num++;
		}
		if (m_MaxSources != 0)
		{
			num++;
		}
		writer.Write(num);
		new ParameterWriter(1, m_FileName, writer);
		new ParameterWriter(2, m_FileSize, writer);
		new ParameterWriter(19, (uint)m_DownPriority, writer);
		new ParameterWriter(23, (uint)m_UpPriority, writer);
		new ParameterWriter(20, (uint)m_FileStatus, writer);
		new ParameterWriter(8, m_Transferred, writer);
		new ParameterWriter(5, m_LastSeenComplete, writer);
		if (m_CategoryID != 0)
		{
			new ParameterWriter(83, m_CategoryID, writer);
		}
		if (m_MyRating > 0)
		{
			new ParameterWriter("lphantRating", m_MyRating, writer);
		}
		if (m_MyComment != null && m_MyComment != "")
		{
			new ParameterWriter("lphantComment", m_MyComment, writer);
		}
		if (m_CorruptedChunks != null)
		{
			foreach (object corruptedChunk in m_CorruptedChunks)
			{
				int value = (int)corruptedChunk;
				new ParameterWriter(112, (uint)value, writer);
			}
		}
		if (m_MaxSources != 0)
		{
			new ParameterWriter("lphantMaxSources", m_MaxSources, writer);
		}
		string text = "";
		string text2 = "";
		for (int i = 0; i != m_Gaps.Count; i++)
		{
			text = '\t' + i.ToString();
			text2 = '\n' + i.ToString();
			if (m_FileFormat == Protocol.PartMet.eMule)
			{
				for (int j = text.Length; j != 10; j++)
				{
					text += " ";
				}
				for (int k = text2.Length; k != 10; k++)
				{
					text2 += " ";
				}
			}
			new ParameterWriter(text, (uint)m_Gaps.GetKey(i), writer);
			new ParameterWriter(text2, (uint)m_Gaps.GetByIndex(i) + 1, writer);
		}
		if (m_UnknownParameters == null)
		{
			return;
		}
		foreach (CParameterReader unknownParameter in m_UnknownParameters)
		{
			new CParametersSaver(unknownParameter.type, unknownParameter.id, unknownParameter.nombreParam, unknownParameter.valorString, unknownParameter.valorNum, writer);
		}
	}

	private bool m_SaveMetEdonkeyOld()
	{
		lock (this)
		{
			FileStream fileStream;
			try
			{
				fileStream = File.Open(m_CompleteNameMet, FileMode.Create, FileAccess.Write, FileShare.None);
			}
			catch
			{
				return false;
			}
			BinaryWriter binaryWriter = new BinaryWriter(fileStream);
			binaryWriter.Write((byte)224);
			binaryWriter.Write((byte)2);
			try
			{
				m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
			}
			catch
			{
				return false;
			}
			binaryWriter.Write((uint)((m_FileDate.Ticks - 621355968000000000L) / 10000000));
			binaryWriter.Write(FileHash);
			m_SaveParameters(binaryWriter);
			if (m_HashSet != null && m_HashSet.Count > 1)
			{
				binaryWriter.Write((byte)1);
				for (int i = 0; i != m_HashSet.Count; i++)
				{
					binaryWriter.Write((byte[])m_HashSet[i]);
				}
			}
			if (m_CrumbsHashSet != null && m_CrumbsHashSet.Count > 0)
			{
				binaryWriter.Write((byte)1);
				for (int j = 0; j != m_CrumbsHashSet.Count; j++)
				{
					binaryWriter.Write((byte[])m_CrumbsHashSet[j]);
				}
			}
			else
			{
				binaryWriter.Write((byte)0);
			}
			binaryWriter.Flush();
			binaryWriter.Close();
			fileStream.Close();
			return true;
		}
	}

	public bool SaveMet()
	{
		if (m_FileFormat == Protocol.PartMet.eDonkeyOld)
		{
			return m_SaveMetEdonkeyOld();
		}
		lock (this)
		{
			FileStream fileStream;
			try
			{
				fileStream = File.Open(m_CompleteNameMet, FileMode.Create, FileAccess.Write, FileShare.None);
			}
			catch (Exception)
			{
				return false;
			}
			BinaryWriter binaryWriter = new BinaryWriter(fileStream);
			binaryWriter.Write((byte)224);
			try
			{
				m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
			}
			catch
			{
				return false;
			}
			m_FileDate = DateTime.Now;
			binaryWriter.Write((uint)((m_FileDate.Ticks - 621355968000000000L) / 10000000));
			binaryWriter.Write(FileHash);
			binaryWriter.Write((ushort)m_HashSet.Count);
			for (int i = 0; i != m_HashSet.Count; i++)
			{
				binaryWriter.Write((byte[])m_HashSet[i]);
			}
			m_SaveParameters(binaryWriter);
			binaryWriter.Flush();
			binaryWriter.Close();
			fileStream.Close();
			return true;
		}
	}

	public bool SaveMetBackup()
	{
		if (m_MetFileCorrect(m_CompleteNameMet))
		{
			File.Copy(m_CompleteNameMet, m_CompleteNameMet + ".backup", overwrite: true);
			return true;
		}
		return false;
	}

	private bool m_LoadChunkStatus()
	{
		m_ChunksStatus = new byte[m_NumChunks];
		for (int i = 0; i != m_ChunksStatus.Length; i++)
		{
			m_ChunksStatus[i] = 1;
			if (IsEmptyChunk(i))
			{
				m_ChunksStatus[i] = 0;
			}
			if (m_ChunkCompleted(i))
			{
				m_ChunksStatus[i] = 3;
				m_isEmpty = false;
			}
		}
		return true;
	}

	public bool IsEmptyChunk(int chunk_number)
	{
		uint start = (uint)(9728000uL * (ulong)chunk_number);
		uint num = (uint)(9728000L * (long)(chunk_number + 1) - 1);
		if (num >= m_FileSize)
		{
			num = m_FileSize - 1;
		}
		if (m_IsEmptyBlock(start, num))
		{
			return true;
		}
		return false;
	}

	private bool m_ChunkCompleted(int chunk_number)
	{
		uint start = (uint)(9728000uL * (ulong)chunk_number);
		uint num = (uint)((int)(9728000L * (long)(chunk_number + 1)) - 1);
		if (num > m_FileSize)
		{
			num = m_FileSize - 1;
		}
		if (m_isFilled(start, num))
		{
			return true;
		}
		return false;
	}

	private bool m_CheckCompleteChunk(uint start, uint end)
	{
		return m_CheckCompleteChunk(start, end, toComplete: true, null);
	}

	private bool m_CheckCompleteChunk(uint start, uint end, bool toComplete, ArrayList calculatedHashSet)
	{
		bool result = false;
		for (int i = (int)(start / 9728000); i <= (int)((end - 1) / 9728000); i++)
		{
			if (m_ChunkCompleted(i) || (m_CorruptedChunks != null && m_CorruptedChunks.Contains(i)))
			{
				uint num = (uint)(9728000uL * (ulong)i);
				uint num2 = (uint)((int)(9728000L * (long)(i + 1)) - 1);
				if (num2 >= m_FileSize)
				{
					num2 = m_FileSize - 1;
				}
				byte[] Hash = null;
				if (calculatedHashSet != null)
				{
					if (calculatedHashSet.Count > i)
					{
						Hash = (byte[])calculatedHashSet[i];
					}
				}
				else
				{
					byte[] chunk = ReadBlock(num, num2, m_CorruptedChunks != null && m_CorruptedChunks.Contains(i));
					Hash = CHash.HashChunk(chunk);
					chunk = null;
					GC.Collect();
				}
				byte[] Hash2 = null;
				if (m_HashSet.Count > i)
				{
					Hash2 = (byte[])m_HashSet[i];
				}
				if (Hash2 != null && CKernel.SameHash(ref Hash, ref Hash2))
				{
					if (m_CorruptedChunks != null && m_CorruptedChunks.Contains(i))
					{
						m_CorruptedChunks.Remove(i);
						m_FillGap(num, num2);
						CLog.Log(Constants.Log.Info, "ICH_SAVEDPART", i.ToString());
					}
					m_ChunksStatus[i] = 3;
					CLog.Log(Constants.Log.Verbose, "Chunk verified and completed " + i + " " + m_FileName);
					if (m_isEmpty)
					{
						m_isEmpty = false;
						CKernel.FilesList.EmptyFileToSharedFile(this);
					}
					else
					{
						m_isEmpty = false;
					}
					if (toComplete)
					{
						CheckCompleteFile();
					}
					result = true;
				}
				else
				{
					if (m_CorruptedChunks != null && m_CorruptedChunks.Contains(i) && (!m_CorruptedChunks.Contains(i) || !m_ChunkCompleted(i)))
					{
						continue;
					}
					if (CKernel.Preferences.GetBool("ICHEnabled"))
					{
						if (m_CorruptedChunks == null)
						{
							m_CorruptedChunks = new ArrayList();
						}
						if (!m_CorruptedChunks.Contains(i))
						{
							m_CorruptedChunks.Add(i);
						}
					}
					CLog.Log(Constants.Log.Info, "FIL_PARTCORRUPT", i, m_FileName);
					m_ChunksStatus[i] = 0;
					m_AddGap(num, num2);
					m_TryToRecoverCorruptedPartCCH(i);
				}
			}
			else if (m_ChunksStatus[i] == 2 && !RequestingBlocksInChunk(i))
			{
				m_ChunksStatus[i] = 1;
			}
		}
		return result;
	}

	private void m_TryToRecoverCorruptedPartCCH(int chunkNumber)
	{
		if (m_CrumbsHashSet == null || m_CrumbsHashSet.Count == 0)
		{
			return;
		}
		CLog.Log(Constants.Log.Verbose, "Trying to recover corrupted part with CCH " + m_FileName);
		uint num = (uint)(9728000uL * (ulong)chunkNumber);
		uint num2 = (uint)((int)(9728000L * (long)(chunkNumber + 1)) - 1);
		if (num2 >= m_FileSize)
		{
			num2 = m_FileSize - 1;
		}
		byte[] chunk = ReadBlock(num, num2, esCorrupto: true);
		ArrayList arrayList = CHash.HashCrumbsInChunk(chunk);
		if (arrayList.Count != 20 && num2 != m_FileSize - 1)
		{
			return;
		}
		int num3 = 0;
		for (uint num4 = 0u; num4 < arrayList.Count; num4++)
		{
			byte[] Hash = (byte[])arrayList[(int)num4];
			byte[] Hash2 = (byte[])m_CrumbsHashSet[(int)num4 + 20 * chunkNumber];
			if (CKernel.SameCrumb(ref Hash, ref Hash2))
			{
				CLog.Log(Constants.Log.Verbose, "Crumb " + num4 + " in chunk " + chunkNumber + " is OK");
				m_FillGap(num + num4 * 486400, num + (num4 + 1) * 486400 - 1);
				m_ChunksStatus[chunkNumber] = 1;
				num3++;
			}
			else
			{
				CLog.Log(Constants.Log.Verbose, "Crumb " + num4 + " in chunk " + chunkNumber + " is WRONG");
			}
		}
		if (num3 > 0)
		{
			CLog.Log(Constants.Log.Info, "CCH_RECOVER", new string[4]
			{
				(num3 * 475).ToString(),
				9500.ToString(),
				chunkNumber.ToString(),
				FileName
			});
		}
	}

	public bool RequestingBlocksInChunk(int chunkNumber)
	{
		uint num = (uint)(chunkNumber * 9728000);
		uint num2 = (uint)((chunkNumber + 1) * 9728000 - 1);
		for (int i = 0; i != m_RequestingBlocks.Count; i++)
		{
			if ((uint)m_RequestingBlocks.GetKey(i) <= num && (uint)m_RequestingBlocks.GetByIndex(i) >= num)
			{
				return true;
			}
			if ((uint)m_RequestingBlocks.GetKey(i) <= num2 && (uint)m_RequestingBlocks.GetByIndex(i) >= num2)
			{
				return true;
			}
			if ((uint)m_RequestingBlocks.GetKey(i) >= num && (uint)m_RequestingBlocks.GetByIndex(i) <= num2)
			{
				return true;
			}
		}
		return false;
	}

	public bool CheckCompleteFile()
	{
		lock (this)
		{
			if ((m_CompleteFileThread == null || !m_CompleteFileThread.IsAlive) && m_Gaps.Count == 0)
			{
				FileStatus = Protocol.FileState.Completing;
				m_CompleteFileThread = new Thread(m_ThreadCompleteFile);
				m_CompleteFileThread.Name = "Hash Complete File";
				m_CompleteFileThread.Start();
			}
		}
		return true;
	}

	private void m_ThreadCompleteFile()
	{
		CHash cHash = new CHash();
		while (m_isReadingFile || m_isWritingFile)
		{
			Thread.Sleep(500);
		}
		m_isWritingFile = true;
		if (!m_LoadedFile && !m_MyFile.CanRead)
		{
			m_LoadedFile = true;
			m_MyFile = new FileStream(m_CompleteName, FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.Read);
		}
		byte[] Hash = cHash.DoFileHash(m_MyFile);
		m_isWritingFile = false;
		if (!CKernel.SameHash(ref Hash, ref FileHash))
		{
			if (m_MyFile.Length > 0)
			{
				m_CheckCompleteChunk(0u, m_FileSize - 1, toComplete: false, cHash.HashSet);
			}
			else
			{
				m_Gaps.Add(0u, m_FileSize - 1);
				m_NumChunks = 0;
				m_ChunksStatus = new byte[m_NumChunks];
				for (int i = 0; i != m_ChunksStatus.Length; i++)
				{
					m_ChunksStatus[i] = 0;
				}
				m_HashSet = new ArrayList(m_NumChunks);
				CLog.Log(Constants.Log.Notify, "Corrupted file: " + m_FileName + ". Returning to download the complete file.");
			}
		}
		if (m_Gaps.Count > 0)
		{
			FileStatus = Protocol.FileState.Ready;
			CLog.Log(Constants.Log.Notify, "Corrupted file: " + m_FileName + ". Returning to download the corrupted chunks.");
		}
		else
		{
			if (!m_CloseFileWrite())
			{
				return;
			}
			if (m_CategoryID != 0)
			{
				CCategory categoryByID = CKernel.CategoriesList.GetCategoryByID(m_CategoryID);
				if (categoryByID != null)
				{
					m_FileFolder = categoryByID.Folder;
				}
				if (categoryByID == null || m_FileFolder == null || m_FileFolder.Length == 0 || !Directory.Exists(m_FileFolder))
				{
					m_FileFolder = CKernel.Preferences.GetStringArray("SharedFolders")[0];
				}
			}
			else
			{
				m_FileFolder = CKernel.Preferences.GetStringArray("SharedFolders")[0];
			}
			if (!Directory.Exists(m_FileFolder))
			{
				Directory.CreateDirectory(m_FileFolder);
			}
			string fileName = m_FileName;
			fileName = fileName.Replace("|", "");
			fileName = fileName.Replace("\\", "");
			fileName = fileName.Replace("/", "");
			fileName = fileName.Replace(":", "");
			fileName = fileName.Replace("*", "");
			fileName = fileName.Replace("?", "");
			fileName = fileName.Replace("<", "");
			fileName = fileName.Replace(">", "");
			Regex regex = new Regex("^con$|^prn$|(^lpt[0-9]$)|(^com[0-9]$)|(^con\\.)|(^prn\\.)|(^lpt[0-9]\\.)|(^com[0-9]\\.)", RegexOptions.IgnoreCase);
			Match match = regex.Match(fileName);
			if (match.Success)
			{
				fileName = "_" + fileName;
			}
			if (m_FileFolder.Length + fileName.Length >= 260)
			{
				int num = 260 - (m_FileFolder.Length + 1);
				int num2 = fileName.LastIndexOf(".");
				fileName = ((num2 <= (uint)(fileName.Length - num)) ? fileName.Substring(0, num - 1) : (fileName.Substring(0, num2 - 1 - (fileName.Length - num)) + fileName.Substring(num2, fileName.Length - num2)));
			}
			string text = Path.Combine(m_FileFolder, fileName);
			int num3 = 0;
			while (File.Exists(text))
			{
				fileName = string.Concat("[" + num3 + "] ", fileName);
				if (m_FileFolder.Length + fileName.Length >= 260)
				{
					int num4 = 260 - (m_FileFolder.Length + 1);
					int num5 = fileName.LastIndexOf(".");
					fileName = ((num5 <= (uint)(fileName.Length - num4)) ? fileName.Substring(0, num4 - 1) : (fileName.Substring(0, num5 - 1 - (fileName.Length - num4)) + fileName.Substring(num5, fileName.Length - num5)));
				}
				text = Path.Combine(m_FileFolder, fileName);
				num3++;
			}
			FileName = fileName;
			try
			{
				File.Move(m_CompleteName, text);
				m_Completed = true;
				m_CompleteName = text;
				m_FileDetails.DiskFileName = m_CompleteName;
				m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
				CKernel.FilesList.SaveList("");
				CKernel.FilesList.CompleteFile(CKernel.HashToString(FileHash));
				File.Delete(m_CompleteNameMet);
				File.Delete(m_CompleteNameMet + ".backup");
			}
			catch (Exception)
			{
				CLog.Log(Constants.Log.Notify, "ERR1_COMPLETED", m_FileName);
				CKernel.FilesList.StopFile(Hash);
			}
		}
	}

	public byte[] ReadBlock(uint in_inicio, uint in_fin, bool esCorrupto)
	{
		if (m_isFilled(in_inicio, in_fin) || esCorrupto)
		{
			byte[] array = new byte[in_fin - in_inicio + 1];
			lock (this)
			{
				if (m_OpenFileRead())
				{
					m_MyFile.Seek(in_inicio, SeekOrigin.Begin);
					m_MyFile.Read(array, 0, array.Length);
					m_CloseFile();
					return array;
				}
			}
		}
		return null;
	}

	public bool WriteBlock(uint start, uint end, byte[] content)
	{
		lock (this)
		{
			if (!m_RequestingBlocks.ContainsKey(start) && !m_IsEmptyBlock(start, end))
			{
				return true;
			}
			bool flag = false;
			if (m_IsEmptyBlock(start, end))
			{
				if (m_CanWrite())
				{
					while (m_isReadingFile || m_isWritingFile)
					{
						Thread.Sleep(500);
					}
					if (FileStatus == Protocol.FileState.Complete || FileStatus == Protocol.FileState.Completing)
					{
						return true;
					}
					m_isWritingFile = true;
					bool flag2 = false;
					while (!flag2)
					{
						try
						{
							m_MyFile.Lock(0L, m_FileSize - 1);
							flag2 = true;
						}
						catch (Exception)
						{
							Thread.Sleep(500);
						}
					}
					try
					{
						if (end >= (uint)m_MyFile.Length)
						{
							m_MyFile.SetLength((long)end + 1L);
						}
						m_MyFile.Seek(start, SeekOrigin.Begin);
						m_MyFile.Write(content, 0, (int)(end - start + 1));
						m_MyFile.Flush();
						content = null;
						m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
						m_Transferred += end - start + 1;
						m_isWritingFile = false;
						flag = true;
						m_FillGap(start, end);
						RemoveRequestedBlock(start, end);
					}
					catch (Exception ex2)
					{
						flag = false;
						m_isWritingFile = false;
						CLog.Log(Constants.Log.Notify, "DISK_FULL");
						CLog.Log(Constants.Log.Info, ex2.ToString());
					}
					m_MyFile.Unlock(0L, m_FileSize - 1);
					bool flag3 = false;
					if (flag)
					{
						flag3 = m_CheckCompleteChunk(start, end);
					}
					if (!m_Completed)
					{
						bool flag4 = SaveMet();
						if (!flag4)
						{
							CLog.Log(Constants.Log.Info, "Error saving met");
						}
						if (flag && flag4 && flag3)
						{
							SaveMetBackup();
						}
					}
				}
			}
			else
			{
				RemoveRequestedBlock(start, end);
				flag = true;
				CLog.Log(Constants.Log.Verbose, "[File] Sending to write writed block: " + start + " - " + end + " (" + m_FileName + ")");
			}
			return flag;
		}
	}

	private bool m_isFilled(uint start, uint end)
	{
		if (end < start || end >= m_FileSize)
		{
			return false;
		}
		if (m_Completed)
		{
			return true;
		}
		if (m_SomethingInGaps(start, end))
		{
			return false;
		}
		return true;
	}

	private bool m_IsEmptyBlock(uint start, uint end)
	{
		if (m_Completed)
		{
			return false;
		}
		if (end < start || end >= m_FileSize)
		{
			return false;
		}
		if (m_IsInGaps(start, end))
		{
			return true;
		}
		return false;
	}

	private bool m_SomethingInGaps(uint start, uint end)
	{
		if (m_Gaps != null)
		{
			for (int i = 0; i != m_Gaps.Count; i++)
			{
				if ((uint)m_Gaps.GetKey(i) > end)
				{
					return false;
				}
				if ((uint)m_Gaps.GetKey(i) >= start && (uint)m_Gaps.GetKey(i) <= end)
				{
					return true;
				}
				if ((uint)m_Gaps.GetByIndex(i) >= start && (uint)m_Gaps.GetByIndex(i) <= end)
				{
					return true;
				}
				if ((uint)m_Gaps.GetKey(i) <= start && (uint)m_Gaps.GetByIndex(i) >= end)
				{
					return true;
				}
			}
		}
		return false;
	}

	private bool m_IsInGaps(uint inicio, uint fin)
	{
		if (m_Gaps != null)
		{
			for (int i = 0; i != m_Gaps.Count; i++)
			{
				if ((uint)m_Gaps.GetKey(i) > inicio)
				{
					return false;
				}
				if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= fin)
				{
					return true;
				}
				if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= inicio && (uint)m_Gaps.GetByIndex(i) < fin)
				{
					inicio = (uint)m_Gaps.GetByIndex(i) + 1;
				}
			}
		}
		return false;
	}

	private bool m_FillGap(uint inicio, uint fin)
	{
		lock (this)
		{
			if (m_Gaps != null)
			{
				for (int i = 0; i < m_Gaps.Count; i++)
				{
					if ((uint)m_Gaps.GetKey(i) > inicio)
					{
						if ((uint)m_Gaps.GetKey(i) > fin)
						{
							return false;
						}
						inicio = (uint)m_Gaps.GetKey(i);
					}
					if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= fin)
					{
						uint num = (uint)m_Gaps.GetKey(i);
						uint num2 = (uint)m_Gaps.GetByIndex(i);
						m_Gaps.Remove(m_Gaps.GetKey(i));
						i--;
						if (num < inicio)
						{
							m_Gaps.Add(num, inicio - 1);
							i++;
						}
						if (num2 > fin)
						{
							m_Gaps.Add(fin + 1, num2);
							i++;
						}
						return true;
					}
					if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= inicio && (uint)m_Gaps.GetByIndex(i) < fin)
					{
						uint num = (uint)m_Gaps.GetKey(i);
						uint num2 = (uint)m_Gaps.GetByIndex(i);
						m_Gaps.Remove(m_Gaps.GetKey(i));
						i--;
						if (num < inicio)
						{
							m_Gaps.Add(num, inicio - 1);
							i++;
						}
						inicio = num2 + 1;
					}
				}
				return false;
			}
			return false;
		}
	}

	public bool GetNewBlock(ref uint start, ref uint end)
	{
		if (m_IsEmptyBlock(start, end))
		{
			if (BlockNotRequested(start, start))
			{
				AddRequestingBlock(start, end);
				for (int i = (int)(start / 9728000); i <= (int)((end - 1) / 9728000); i++)
				{
					uint inicio = (uint)(9728000uL * (ulong)i);
					uint fin = (uint)((int)(9728000L * (long)(i + 1)) - 1);
					if (AnythingToRequest(inicio, fin))
					{
						m_ChunksStatus[i] = 1;
					}
					else
					{
						m_ChunksStatus[i] = 2;
					}
				}
				return true;
			}
			return false;
		}
		if (m_isFilled(start, end))
		{
			return false;
		}
		for (int j = 0; j != m_Gaps.Count; j++)
		{
			if ((uint)m_Gaps.GetKey(j) >= end || (uint)m_Gaps.GetByIndex(j) <= start)
			{
				continue;
			}
			uint num = start;
			uint num2 = end;
			if ((uint)m_Gaps.GetKey(j) > start)
			{
				num = (uint)m_Gaps.GetKey(j);
			}
			if ((uint)m_Gaps.GetByIndex(j) < end)
			{
				num2 = (uint)m_Gaps.GetByIndex(j);
			}
			if (!BlockNotRequested(num, num2))
			{
				continue;
			}
			start = num;
			end = num2;
			AddRequestingBlock(start, end);
			for (int k = (int)(start / 9728000); k <= (int)((end - 1) / 9728000); k++)
			{
				uint inicio2 = (uint)(9728000uL * (ulong)k);
				uint fin2 = (uint)((int)(9728000L * (long)(k + 1)) - 1);
				if (AnythingToRequest(inicio2, fin2))
				{
					m_ChunksStatus[k] = 1;
				}
				else
				{
					m_ChunksStatus[k] = 2;
				}
			}
			return true;
		}
		return false;
	}

	public bool GetRequestingBlock(ref uint start, ref uint end, CFileBlock[] blocks)
	{
		if (m_RequestingBlocks == null)
		{
			return false;
		}
		bool result = false;
		try
		{
			for (int i = 0; i < m_RequestingBlocks.Count; i++)
			{
				uint num = (uint)m_RequestingBlocks.GetKey(i);
				uint num2 = (uint)m_RequestingBlocks.GetByIndex(i);
				if ((blocks[0] == null || num != blocks[0].start || num2 != blocks[0].end) && (blocks[1] == null || num != blocks[1].start || num2 != blocks[1].end) && (blocks[2] == null || num != blocks[2].start || num2 != blocks[2].end))
				{
					start = num;
					end = num2;
					result = true;
					Random random = new Random();
					if (random.Next(m_RequestingBlocks.Count - 1) <= 1)
					{
						break;
					}
				}
			}
		}
		catch
		{
			return false;
		}
		return result;
	}

	public bool GetNewBlockInChunk(uint chunk, ref uint start, ref uint end)
	{
		lock (this)
		{
			if (m_ChunksStatus[chunk] == 3)
			{
				return false;
			}
			if (m_ChunksStatus[chunk] == 0)
			{
				start = chunk * 9728000;
				end = start + 184320 - 1;
				if (end >= m_FileSize)
				{
					end = m_FileSize - 1;
					m_ChunksStatus[chunk] = 2;
				}
				else
				{
					m_ChunksStatus[chunk] = 1;
				}
				AddRequestingBlock(start, end);
				return true;
			}
			for (uint num = 0u; num <= 52; num++)
			{
				uint num2 = 9728000 * chunk + num * 184320;
				uint num3 = 9728000 * chunk + (num + 1) * 184320 - 1;
				if (num3 >= m_FileSize)
				{
					num3 = m_FileSize - 1;
				}
				if (num3 >= 9728000 * (chunk + 1))
				{
					num3 = 9728000 * (chunk + 1) - 1;
				}
				if (num2 >= m_FileSize)
				{
					return false;
				}
				while (num2 <= num3 && !m_IsEmptyBlock(num2, num3))
				{
					if (m_isFilled(num2, num3))
					{
						num2 = num3 + 1;
						continue;
					}
					bool flag = false;
					for (int i = 0; i != m_Gaps.Count; i++)
					{
						if ((uint)m_Gaps.GetKey(i) >= num2 && (uint)m_Gaps.GetKey(i) <= num3)
						{
							flag = true;
							num2 = (uint)m_Gaps.GetKey(i);
							if (num3 >= (uint)m_Gaps.GetByIndex(i))
							{
								num3 = (uint)m_Gaps.GetByIndex(i);
							}
							break;
						}
						if ((uint)m_Gaps.GetByIndex(i) >= num2 && (uint)m_Gaps.GetByIndex(i) <= num3)
						{
							flag = true;
							num3 = (uint)m_Gaps.GetByIndex(i);
							break;
						}
					}
					if (!flag)
					{
						num2 = num3 + 1;
					}
				}
				if (num2 <= num3 && BlockNotRequested(num2, num3))
				{
					start = num2;
					end = num3;
					AddRequestingBlock(start, end);
					bool flag2 = true;
					uint num4 = 9728000 * (chunk + 1) - 1;
					if (num3 >= m_FileSize)
					{
						num3 = m_FileSize - 1;
					}
					uint num5 = 9728000 * chunk;
					if (num5 < num2 && AnythingToRequest(num5, num2 - 1))
					{
						flag2 = false;
					}
					if (num4 > num3 && AnythingToRequest(num3 + 1, num4))
					{
						flag2 = false;
					}
					if (flag2)
					{
						m_ChunksStatus[chunk] = 2;
					}
					else
					{
						m_ChunksStatus[chunk] = 1;
					}
					return true;
				}
			}
		}
		return false;
	}

	public bool RemainingToAskInChunk(int chunk_number)
	{
		uint inicio = (uint)(9728000uL * (ulong)chunk_number);
		uint num = (uint)(9728000L * (long)(chunk_number + 1) - 1);
		if (num >= m_FileSize)
		{
			num = m_FileSize - 1;
		}
		if (AnythingToRequest(inicio, num))
		{
			return true;
		}
		return false;
	}

	public bool AnythingToRequest(uint inicio, uint fin)
	{
		for (int i = 0; i != m_RequestingBlocks.Count; i++)
		{
			if ((uint)m_RequestingBlocks.GetKey(i) > fin)
			{
				return m_SomethingInGaps(inicio, fin);
			}
			if (inicio < (uint)m_RequestingBlocks.GetKey(i) && m_SomethingInGaps(inicio, (uint)m_RequestingBlocks.GetKey(i) - 1))
			{
				return true;
			}
			if ((uint)m_RequestingBlocks.GetByIndex(i) >= inicio && fin > (uint)m_RequestingBlocks.GetByIndex(i))
			{
				inicio = (uint)m_RequestingBlocks.GetByIndex(i) + 1;
			}
			if (fin <= (uint)m_RequestingBlocks.GetByIndex(i))
			{
				return false;
			}
		}
		return m_SomethingInGaps(inicio, fin);
	}

	public bool AddRequestingBlock(uint start, uint end)
	{
		m_RequestingBlocks.Add(start, end);
		return true;
	}

	public bool RemoveRequestedBlock(uint start, uint end)
	{
		lock (this)
		{
			if (!m_RequestingBlocks.ContainsKey(start))
			{
				return true;
			}
			m_RequestingBlocks.Remove(start);
			for (uint num = start / 9728000; num <= end / 9728000; num++)
			{
				if (IsEmptyChunk((int)num))
				{
					if (!RequestingBlocksInChunk((int)num))
					{
						m_ChunksStatus[num] = 0;
					}
					else
					{
						m_ChunksStatus[num] = 1;
					}
				}
				else if (AnythingToRequest(num * 9728000, (num + 1) * 9728000 - 1))
				{
					m_ChunksStatus[num] = 1;
				}
			}
			return true;
		}
	}

	public bool BlockNotRequested(uint inicio, uint fin)
	{
		if (m_RequestingBlocks.ContainsKey(inicio))
		{
			return false;
		}
		return true;
	}

	public void CloseFile()
	{
		m_CloseFileWrite();
	}

	public void CancelFile()
	{
		m_CloseFileWrite();
		try
		{
			File.Delete(m_CompleteNameMet);
			File.Delete(m_CompleteNameMet + ".backup");
			string directoryName = Path.GetDirectoryName(m_CompleteNameMet);
			File.Delete(Path.Combine(directoryName, m_PartFileName));
		}
		catch
		{
		}
	}

	public bool CrumbsHashSetNeeded()
	{
		if (m_CrumbsHashSet != null)
		{
			return m_CrumbsHashSet.Count == 0;
		}
		return true;
	}

	public bool HashSetNeeded()
	{
		if (m_NumChunks == 0)
		{
			if (CHash.GetBadChunksCount(m_FileSize) == 1)
			{
				if (HashSet == null || HashSet.Count == 0)
				{
					ArrayList arrayList = new ArrayList();
					arrayList.Add(FileHash);
					HashSet = arrayList;
				}
				return false;
			}
			return true;
		}
		return false;
	}

	private bool m_OpenFileRead()
	{
		lock (this)
		{
			while (m_isReadingFile || m_isWritingFile)
			{
				Thread.Sleep(2000);
			}
			m_isReadingFile = true;
			if (!m_LoadedFile && !m_ReadingReady)
			{
				try
				{
					m_MyFile = new FileStream(m_CompleteName, FileMode.Open, FileAccess.Read, FileShare.Read);
					m_ReadingReady = true;
					return true;
				}
				catch (FileNotFoundException)
				{
					m_ReadingReady = false;
					m_isReadingFile = false;
				}
				catch (Exception)
				{
					m_ReadingReady = false;
					m_isReadingFile = false;
				}
			}
		}
		return true;
	}

	private bool m_CreateWriteFile()
	{
		lock (this)
		{
			if (!m_LoadedFile && !m_Completed)
			{
				try
				{
					m_MyFile = new FileStream(m_CompleteName, FileMode.Create, FileAccess.ReadWrite, FileShare.Read);
					m_LoadedFile = true;
					return true;
				}
				catch (FileNotFoundException)
				{
					m_LoadedFile = false;
				}
				catch (Exception)
				{
					m_LoadedFile = false;
				}
			}
		}
		return false;
	}

	private bool m_CloseFileWrite()
	{
		lock (this)
		{
			if (m_LoadedFile && !m_Completed)
			{
				while (m_isReadingFile || m_isWritingFile)
				{
					Thread.Sleep(2000);
				}
				m_MyFile.Close();
				m_LoadedFile = false;
				return true;
			}
		}
		return false;
	}

	private bool m_OpenFileWrite()
	{
		lock (this)
		{
			if (!m_LoadedFile && !m_Completed)
			{
				try
				{
					m_MyFile = new FileStream(m_CompleteName, FileMode.Open, FileAccess.ReadWrite, FileShare.Read);
					m_LoadedFile = true;
					return true;
				}
				catch (FileNotFoundException)
				{
					m_LoadedFile = false;
				}
				catch (Exception)
				{
					m_LoadedFile = false;
				}
			}
		}
		return false;
	}

	private bool m_CanWrite()
	{
		if (m_Completed)
		{
			return false;
		}
		if (!m_LoadedFile)
		{
			return false;
		}
		if (m_MyFile.CanWrite)
		{
			return true;
		}
		return false;
	}

	private bool m_CloseFile()
	{
		lock (this)
		{
			if (m_ReadingReady)
			{
				try
				{
					m_MyFile.Close();
					m_MyFile = null;
					m_isReadingFile = false;
					m_ReadingReady = false;
					return true;
				}
				catch (Exception)
				{
				}
			}
			m_isReadingFile = false;
		}
		return false;
	}

	public uint GetRemainingBytes()
	{
		if (m_Gaps == null)
		{
			return 0u;
		}
		uint num = 0u;
		for (int i = 0; i != m_Gaps.Count; i++)
		{
			num += (uint)m_Gaps.GetByIndex(i) - (uint)m_Gaps.GetKey(i) + 1;
		}
		return num;
	}
}
